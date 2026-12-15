# CODING_STANDARDS.md

The rules a reviewer checks a PR against. Only judgement calls live here: a rule a tool can
check is a check instead (listed at the end), and process rules live in `AGENTS.md`. Rule IDs
are stable; a deleted rule leaves a gap.

## General

- **G1.** This repo is public. No material from the private repo in code, commits, PR text or
  issue comments: no customer, pilot, pricing or internal infrastructure details.
- **G2.** Default to the simplest solution that works. No abstractions the task did not ask for.
- **G3.** A surprise that took real debugging time and is not plain from the code gets a
  `docs/FINDINGS.md` entry (newest at the top, `Symptom / Cause / Rule`) in the same task.
- **G7.** CI reads signing keys and secrets only from `secrets.*`, never from a file in the repo
  or a value in a workflow. (A committed secret is caught by the checks below.)
- **G8.** A split of a file over the 5000-token cap, in its own commit before the change, is in
  scope: never flag it as scope creep, check only that behaviour stayed the same.
- **G9.** Names in code, UI text and docs use the `GLOSSARY.md` terms. The CI job `glossary`
  checks the `_Avoid_` entries without a qualifier; the reviewer checks the qualified ones.
- **G10.** A product *why* (a decision that is hard to reverse, surprising without context, and
  the result of a real trade-off) goes in an ADR in `docs/adr/`, not in a code comment; the comment
  may point to the ADR. Reversing a decision means a new ADR that says which one it replaces.
- **G11.** A new check ships with a bad fixture it must flag, and fails when it checked zero
  files: a check that scanned nothing proves nothing (`scripts/check_semgrep.py` shows how).

## Server contract

- **C1.** A change to what the app sends to or reads from the server lands in
  `docs/server-contract.md` in the same PR, and follows the contract phase line in `AGENTS.md`.
- **C2.** When the app starts depending on a new endpoint, the `server-contract` job in
  `.github/workflows/release.yml` gets a line for it.
- **C3.** A change to what leaves the machine updates the "What leaves the machine" table in
  `docs/ARCHITECTURE.md` in the same PR.

## Frontend (React + TypeScript)

- **F2.** UI text goes through `t()` with a key in `src/i18n/de.ts`, in German with real umlauts
  (`ä ö ü ß`, never `ae`/`oe`/`ue`/`ss`).
- **F3.** Every `listen` cleanup has the `cancelled` guard and survives a second teardown. (A
  direct unlisten call is the Semgrep rule `direct-unlisten-call`.)
  Source: `docs/findings/2026-09-and-earlier.md` 2026-09-04.

## Rust

- **R2.** A clippy lint is fixed, not allowed away. An `#[allow]` is the last resort, and its
  `reason` says why the fix would be worse, not what the lint is. (That a reason exists is a
  check, below.)
- **R3.** Monitor geometry: never combine `Monitor::scale_factor()` with
  `Monitor::width()/height()/x()/y()`; derive the density from the capture
  (`capture_image().width() / Monitor::width()`). Source: `docs/findings/2026-09-and-earlier.md`
  2026-08-29.
- **R4.** A side effect that must accompany a state change lives inside the function that makes
  the change, not beside each call. Source: `docs/findings/2026-09-and-earlier.md` 2026-09-04.
- **R5.** A platform-only dependency goes in the matching `[target.'cfg(...)'.dependencies]`
  table of `src-tauri/Cargo.toml`, not in `[dependencies]`. (That both platforms build is a
  check, below.)

## Tests

- **T2.** A test that reads source text normalises line endings first
  (`include_str!(...).replace("\r\n", "\n")`). Source: `docs/findings/2026-09-and-earlier.md`
  2026-09-04.
- **T3.** A tool that walks the tree (test runner, linter, formatter) excludes
  `.claude/worktrees/**` in its own config. Source: `docs/FINDINGS.md` 2026-11-14.
- **T4.** An e2e test waits for the UI (a visible button) before changing window state, and checks
  the state still holds a second later. Source: `docs/FINDINGS.md` 2026-10-24.

## Checks that replaced rules

Skip these in review; CI fails on them.

| Former rule | Check |
|---|---|
| F1 TypeScript strict flags | `src/test/tsconfig.test.ts`; `npx tsc --noEmit` |
| F3 direct unlisten call | `.semgrep/unlisten.yml`, run by `python scripts/check_semgrep.py` (CI job `semgrep`) |
| R6 module boundary: only `src-tauri/src/network/` talks HTTP (`reqwest`, `reqwest_eventsource`), so what leaves the machine is one directory to read | `.semgrep/network-boundary.yml`, same script and job; prints `boundaries: checked N files` |
| G6 LF line endings | `.gitattributes` |
| G7 no committed secrets (the `secrets.*` half stays a rule) | `.gitignore`; GitHub secret scanning with push protection |
| R1 `cargo fmt` | CI `cargo fmt --check` |
| R2 clippy clean, an allowed lint says why | CI `cargo clippy --all-targets -- -D warnings`; `allow_attributes_without_reason` in `src-tauri/Cargo.toml` |
| R5 both platforms build | CI `test` matrix (Windows and macOS) |
| One-way Door paths (`AGENTS.md`) | `.github/workflows/one-way-door.yml` labels the PR and appends the checklist |

## Not yet a rule

Candidates only. Review's verdict lists the "Rules this review wanted and could not find" here;
only the owner promotes one into a rule above.

- New behaviour comes with tests at the highest seam that exercises it (a rule in the server repo,
  not yet stated here)
  ([#126](https://github.com/wizi89/sop-recorder/pull/126#issuecomment-7205272561)).

Wanted in two or more Reviews (2026-11-15 to 2026-11-23):

- The Conventional Commit types include `ci:`, `test:` and `fix(ci):`, which `main` already uses
  ([#43](https://github.com/wizi89/sop-recorder/issues/43#issuecomment-6991877837),
  [#54](https://github.com/wizi89/sop-recorder/issues/54#issuecomment-7062712340),
  [#87](https://github.com/wizi89/sop-recorder/issues/87#issuecomment-7086864483)).
- A one-way door checklist for client doors (`docs/server-contract.md`, what leaves the machine);
  the current checklist is the server template
  ([#26](https://github.com/wizi89/sop-recorder/issues/26#issuecomment-7063187576)).
- Whether append-only logs (`CHANGELOG.md`, `docs/FINDINGS.md`) are exempt from the token cap
  ([#26](https://github.com/wizi89/sop-recorder/issues/26#issuecomment-7062991435)).
- Workflows pass actionlint and keep `permissions:` least-privilege
  ([#46](https://github.com/wizi89/sop-recorder/issues/46#issuecomment-7013475487),
  [#54](https://github.com/wizi89/sop-recorder/issues/54#issuecomment-7062712340)).

Wanted in two or more Reviews (2026-11-24 to 2026-11-28):

- New domain terms go into `GLOSSARY.md` in the same PR, and an entry changes when behaviour widens
  what a term means ("visit"
  [#105](https://github.com/wizi89/sop-recorder/pull/105#issuecomment-7143978607); "Transkript",
  "KI-Aufruf", "Unternehmen"
  [#125](https://github.com/wizi89/sop-recorder/pull/125#issuecomment-7205005929); "warm-up",
  "query", "cache", "checked"
  [#127](https://github.com/wizi89/sop-recorder/pull/127#issuecomment-7236269038); Limbo
  [#128](https://github.com/wizi89/sop-recorder/pull/128#issuecomment-7239536385)). Wanted again 2026-12-06 to 2026-12-14: #144, #153, #158, #160, #191, #200, #204, #215, #216, #217, #219, #221.
- Where webview input is validated: a path built from it is checked before it is joined, at the
  `#[tauri::command]` or deeper
  ([#111](https://github.com/wizi89/sop-recorder/pull/111#issuecomment-7176462817),
  [#113](https://github.com/wizi89/sop-recorder/pull/113#issuecomment-7185582522)).
- A unit test waits on background work with a bounded wait, never a wall-clock sleep, and a later
  background job cannot satisfy it
  ([#127](https://github.com/wizi89/sop-recorder/pull/127#issuecomment-7205243901),
  [#127](https://github.com/wizi89/sop-recorder/pull/127#issuecomment-7236269038)). Wanted again 2026-12-06 to 2026-12-14: #144 (twice).

Wanted in two or more Reviews (2026-12-06 to 2026-12-14):

- User-visible text built in Rust (errors a command returns to the UI, toasts, the tray menu) goes
  through `t()`/`de.ts`, or reaches the frontend as a stable code, never as prose the frontend matches.
  F2 covers only frontend text
  ([#159](https://github.com/wizi89/sop-recorder/pull/159#issuecomment-7655208301),
  [#191](https://github.com/wizi89/sop-recorder/pull/191#issuecomment-7674780551),
  [#194](https://github.com/wizi89/sop-recorder/pull/194#issuecomment-7677213990),
  [#195](https://github.com/wizi89/sop-recorder/pull/195#issuecomment-7681746983),
  [#200](https://github.com/wizi89/sop-recorder/pull/200#issuecomment-7682785464),
  [#202](https://github.com/wizi89/sop-recorder/pull/202#issuecomment-7682925745),
  [#205](https://github.com/wizi89/sop-recorder/pull/205#issuecomment-7684646107),
  [#211](https://github.com/wizi89/sop-recorder/pull/211#issuecomment-7690894416),
  [#217](https://github.com/wizi89/sop-recorder/pull/217#issuecomment-7692097798)).
- An owner decision or a behaviour change that narrows or changes an accepted ADR, or a `GLOSSARY.md`
  entry, is written into it in the same PR, before code relies on it
  ([#205](https://github.com/wizi89/sop-recorder/pull/205#issuecomment-7684646107),
  [#206](https://github.com/wizi89/sop-recorder/pull/206#issuecomment-7685014153),
  [#206](https://github.com/wizi89/sop-recorder/pull/206#issuecomment-7686016960),
  [#221](https://github.com/wizi89/sop-recorder/pull/221#issuecomment-7708760046)).
- CHANGELOG lines: whether a change behind a hidden setting needs one, whether `### Removed` is allowed
  in a `changelog.d/` entry, and that a line about behaviour that waits on a server change says so
  ([#195](https://github.com/wizi89/sop-recorder/pull/195#issuecomment-7681746983),
  [#202](https://github.com/wizi89/sop-recorder/pull/202#issuecomment-7682925745),
  [#209](https://github.com/wizi89/sop-recorder/pull/209#issuecomment-7688221139),
  [#199](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7682517682)).
- Whether a slice PR writes `Closes #N` for its parent issue while later slices carry the rest
  ([#153](https://github.com/wizi89/sop-recorder/pull/153#issuecomment-7650000570),
  [#200](https://github.com/wizi89/sop-recorder/pull/200#issuecomment-7682785464)).
- Event names shared between windows (`recordings:open`, `recordings:deleted`) are one exported
  constant, with their payloads written down like the server contract
  ([#205](https://github.com/wizi89/sop-recorder/pull/205#issuecomment-7684646107),
  [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7691192480),
  [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7693908119)).
- A PR body's evidence, check list and pseudo-code are renewed after every rework merge
  ([#199](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7693548202),
  [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7693908119),
  [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7695669653)).
- The door path list follows the ADRs: `capture/unrecorded.rs` (ADR-0007), and code that deletes user
  data automatically
  ([#193](https://github.com/wizi89/sop-recorder/pull/193#issuecomment-7675815118),
  [#206](https://github.com/wizi89/sop-recorder/pull/206#issuecomment-7685014153)).

Wanted once:

- A FINDINGS search covers `docs/findings/` too; the poisoned-mutex source guard is listed (#26).
- A PR that shifts `AGENTS.md` lines updates the `AGENTS.md:N` references (#46).
- A Markdown line width; a written label-state contract between the workflows and the Deps Station
  (#54, the first also
  [#126](https://github.com/wizi89/sop-recorder/pull/126#issuecomment-7205272561)).
- A doc comment width; `docs/PRIVACY.md` kept in step with `docs/ARCHITECTURE.md` (#63; the second
  also [#127](https://github.com/wizi89/sop-recorder/pull/127#issuecomment-7205243901)). Wanted again 2026-12-06 to 2026-12-14: the second, #201.
- Colours come from theme tokens, not hex (#76,
  [#105](https://github.com/wizi89/sop-recorder/pull/105#issuecomment-7143978607)). Wanted again 2026-12-06 to 2026-12-14: #160.
- A test's name claims only what it asserts (#87,
  [#127](https://github.com/wizi89/sop-recorder/pull/127#issuecomment-7205243901)). Wanted again 2026-12-06 to 2026-12-14: #215.
- A unit test lives next to the function it covers; user-facing CHANGELOG lines do not name internal
  files (#92; the first also
  [#114](https://github.com/wizi89/sop-recorder/pull/114#issuecomment-7185727509)).
- An atomic write for files the review screen reads back
  ([#105](https://github.com/wizi89/sop-recorder/pull/105#issuecomment-7143978607)).
- A repeated Win32 read pattern gets one helper
  ([#112](https://github.com/wizi89/sop-recorder/pull/112#issuecomment-7175100443)).
- A guard test that scans source files checks that its file list is complete
  ([#111](https://github.com/wizi89/sop-recorder/pull/111#issuecomment-7176462817)).
- What a PR body writes in place of `Closes #` when the work comes from a FINDINGS entry
  ([#113](https://github.com/wizi89/sop-recorder/pull/113#issuecomment-7185582522)).
- A `#[repr]` enum whose discriminant is stored keeps its `ALL` table checked by a test
  ([#114](https://github.com/wizi89/sop-recorder/pull/114#issuecomment-7185727509)).
- How a `docs/server-contract.md` line looks for an endpoint that needs the bearer, and whether
  moving a function updates its `Source:` pointers in the same PR
  ([#117](https://github.com/wizi89/sop-recorder/pull/117#issuecomment-7186752362)). Wanted again 2026-12-06 to 2026-12-14: `Source:` pointers, #199.
- A comment cites only references that resolve in the repo; a test's doc comment claims only what
  holds now ([#121](https://github.com/wizi89/sop-recorder/pull/121#issuecomment-7188022757)). Wanted again 2026-12-06 to 2026-12-14: #153, #194.
- R3 also covers Tauri's window `scale_factor()`/`outer_size()` paired with another monitor's
  `work_area()`; whether an owner-accepted behaviour change needs a `changelog.d/` entry
  ([#122](https://github.com/wizi89/sop-recorder/pull/122#issuecomment-7191563809)).
- A privacy claim about server behaviour cites its source
  ([#125](https://github.com/wizi89/sop-recorder/pull/125#issuecomment-7205005929)). Wanted again 2026-12-06 to 2026-12-14: #153.
- A function named as a query does not start background work; how an accepted ADR is amended in
  place; a bounded cache states the bound a rule depends on
  ([#127](https://github.com/wizi89/sop-recorder/pull/127#issuecomment-7236269038)). Wanted again 2026-12-06 to 2026-12-14: the ADR amendment, #144, #195.
- The PR body footer: `.claude/skills/pr/SKILL.md` states no attribution rule
  ([#128](https://github.com/wizi89/sop-recorder/pull/128#issuecomment-7239536385)). Wanted again 2026-12-06 to 2026-12-14: #201.
- When a candidate moves from "Wanted once" to "Wanted in two or more", and whether two comments on one
  PR count as two Reviews; whether a FINDINGS Rule may send agents to a door path
  ([#140](https://github.com/wizi89/sop-recorder/pull/140#issuecomment-7461327963)).
- Code in another language embedded in shell (`node -e '...'`) lives in a checked `scripts/*.mjs`; one
  exclusion list per script ([#142](https://github.com/wizi89/sop-recorder/pull/142#issuecomment-7464078294)).
- Whether G9's qualified `_Avoid_` entries apply to CHANGELOG lines and PR titles
  ([#145](https://github.com/wizi89/sop-recorder/pull/145#issuecomment-7495270678)).
- Who removes in-flight notes ("Under way: ... (#147)") from `docs/server-contract.md`
  ([#148](https://github.com/wizi89/sop-recorder/pull/148#issuecomment-7594983123)).
- Where the focused-field masking rule is written down
  ([#144](https://github.com/wizi89/sop-recorder/pull/144#issuecomment-7599203319)).
- UI text uses one form of address (Du or Sie), one ellipsis (`…` or `...`), and one look for a disabled
  control; a user-facing privacy sentence names exactly what is deleted and matches `docs/PRIVACY.md`
  ([#153](https://github.com/wizi89/sop-recorder/pull/153#issuecomment-7650000570),
  [#156](https://github.com/wizi89/sop-recorder/pull/156#issuecomment-7651866025)).
- Background tasks that may refresh the session share one refresh; a `server-contract` GET probe tells
  "route missing" from "auth checked before routing"
  ([#158](https://github.com/wizi89/sop-recorder/pull/158#issuecomment-7652314028)).
- C2 for web app pages the recorder opens, a C3 row for browser opens, and server-issued values in URLs
  are encoded ([#159](https://github.com/wizi89/sop-recorder/pull/159#issuecomment-7655208301)).
- A reader of a stored enum refuses an unknown value instead of defaulting
  ([#191](https://github.com/wizi89/sop-recorder/pull/191#issuecomment-7674780551)).
- A permanent deletion shows its failure to the user; a Tauri command's state guard is tested through
  the guard, not only through its `_in` helper
  ([#194](https://github.com/wizi89/sop-recorder/pull/194#issuecomment-7677213990)).
- What a list does with a file it cannot read
  ([#200](https://github.com/wizi89/sop-recorder/pull/200#issuecomment-7682399417)).
- State derived from what is sent (the upload key) ends when anything it was derived from changes: a
  review edit, a writer `Msg` that changes the payload, settings outside the recording file; a doc
  comment uses a word in the same sense as the column or glossary term of that name (three rounds of
  #199: [1](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7682517682),
  [2](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7688206680),
  [3](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7693548202)).
- A shared safety function's error text fits every caller; a test that sets global state restores it;
  every log site that formats a recording id has a scrubber test or a Semgrep rule (two rounds of #201:
  [1](https://github.com/wizi89/sop-recorder/pull/201#issuecomment-7682917793),
  [2](https://github.com/wizi89/sop-recorder/pull/201#issuecomment-7686919020)).
- Where a predicate shared by several command modules lives; one refusal guard or one per
  `#[tauri::command]`; a claim that an unshipped schema version may change is checked against the
  release tags ([#202](https://github.com/wizi89/sop-recorder/pull/202#issuecomment-7683317805)).
- A hook keeps its listener subscription stable when its callbacks change every render
  ([#204](https://github.com/wizi89/sop-recorder/pull/204#issuecomment-7683872291)).
- Icons and SVG paths are defined once
  ([#205](https://github.com/wizi89/sop-recorder/pull/205#issuecomment-7684286721)).
- An automatic deletion treats "cannot read whether a job runs" as keep; no boolean flag parameters
  ([#206](https://github.com/wizi89/sop-recorder/pull/206#issuecomment-7686016960)).
- A PR that removes a feature fixes the comments elsewhere that describe it; a merge of `main` cleans up
  main's code written against a union the branch narrowed (two rounds of #209:
  [1](https://github.com/wizi89/sop-recorder/pull/209#issuecomment-7688221139),
  [2](https://github.com/wizi89/sop-recorder/pull/209#issuecomment-7691623074)).
- A timeout that must outlast another module's is tied by code, not a comment; a production wait uses a
  notify, a channel or the existing bounded-wait helper, not a new sleep poll (two rounds of #217:
  [1](https://github.com/wizi89/sop-recorder/pull/217#issuecomment-7692859420),
  [2](https://github.com/wizi89/sop-recorder/pull/217#issuecomment-7704952406)).
