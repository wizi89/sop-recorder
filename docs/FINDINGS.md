# Findings

Hard-won, non-obvious facts about the recorder. Each entry cost real debugging time.
Read this before diagnosing anything in capture, window management, or permissions.

**Adding entries:** newest at the top. One entry per finding. Keep the shape
`Symptom / Cause / Rule`, because the symptom is what a future reader will search for.
Only add things that were genuinely surprising: if it is obvious from the code, skip it.

Older entries (2026-09 and earlier): [findings/2026-09-and-earlier.md](./findings/2026-09-and-earlier.md).

---

## 2026-12-15 The cloud setup says "node_modules ready" but `@cogniclone/brand` is missing

**Symptom:** since 2026-12-13, `npm test` and Stryker fail in cloud sessions with `Failed to resolve
import "@cogniclone/brand/theme.js"` (8 to 13 files), also on clean `main`, although the SessionStart
hook printed "node_modules ready". 46 runs: [#177](https://github.com/wizi89/sop-recorder/issues/177#issuecomment-7675690010), [#193](https://github.com/wizi89/sop-recorder/pull/193#issuecomment-7675815118), [#178](https://github.com/wizi89/sop-recorder/issues/178#issuecomment-7676968230), [#194](https://github.com/wizi89/sop-recorder/pull/194#issuecomment-7677213990), [#179](https://github.com/wizi89/sop-recorder/issues/179#issuecomment-7681616657), [#195](https://github.com/wizi89/sop-recorder/pull/195#issuecomment-7681746983), [#181](https://github.com/wizi89/sop-recorder/issues/181#issuecomment-7682222958), [#173](https://github.com/wizi89/sop-recorder/issues/173#issuecomment-7682394339), [#200](https://github.com/wizi89/sop-recorder/pull/200#issuecomment-7682399417), [#199](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7682517682), [#200](https://github.com/wizi89/sop-recorder/pull/200#issuecomment-7682610303), [#200](https://github.com/wizi89/sop-recorder/pull/200#issuecomment-7682785464), [#180](https://github.com/wizi89/sop-recorder/issues/180#issuecomment-7682794937), [#196](https://github.com/wizi89/sop-recorder/issues/196#issuecomment-7682837001), [#196](https://github.com/wizi89/sop-recorder/issues/196#issuecomment-7683205704), [#197](https://github.com/wizi89/sop-recorder/issues/197#issuecomment-7683722623), [#204](https://github.com/wizi89/sop-recorder/pull/204#issuecomment-7683872291), [#205](https://github.com/wizi89/sop-recorder/pull/205#issuecomment-7684286721), [#198](https://github.com/wizi89/sop-recorder/issues/198#issuecomment-7684358009), [#205](https://github.com/wizi89/sop-recorder/pull/205#issuecomment-7684588852), [#205](https://github.com/wizi89/sop-recorder/pull/205#issuecomment-7684646107), [#206](https://github.com/wizi89/sop-recorder/pull/206#issuecomment-7685014153), [#198](https://github.com/wizi89/sop-recorder/issues/198#issuecomment-7685265372), [#206](https://github.com/wizi89/sop-recorder/pull/206#issuecomment-7686016960), [#180](https://github.com/wizi89/sop-recorder/issues/180#issuecomment-7686805327), [#185](https://github.com/wizi89/sop-recorder/issues/185#issuecomment-7688064963), [#173](https://github.com/wizi89/sop-recorder/issues/173#issuecomment-7688072235), [#209](https://github.com/wizi89/sop-recorder/pull/209#issuecomment-7688221139), [#210](https://github.com/wizi89/sop-recorder/issues/210#issuecomment-7690140529), [#212](https://github.com/wizi89/sop-recorder/issues/212#issuecomment-7690746140), [#214](https://github.com/wizi89/sop-recorder/issues/214#issuecomment-7690970758), [#215](https://github.com/wizi89/sop-recorder/pull/215#issuecomment-7691179359), [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7691192480), [#209](https://github.com/wizi89/sop-recorder/pull/209#issuecomment-7691472532), [#209](https://github.com/wizi89/sop-recorder/pull/209#issuecomment-7691623074), [#213](https://github.com/wizi89/sop-recorder/issues/213#issuecomment-7691724637), [#199](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7693322799), [#214](https://github.com/wizi89/sop-recorder/issues/214#issuecomment-7693749230), [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7693908119), [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7695424052), [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7695669653), [#217](https://github.com/wizi89/sop-recorder/pull/217#issuecomment-7704763592), [#218](https://github.com/wizi89/sop-recorder/issues/218#issuecomment-7706653207), [#219](https://github.com/wizi89/sop-recorder/pull/219#issuecomment-7706722716), [#220](https://github.com/wizi89/sop-recorder/issues/220#issuecomment-7708285817), [#221](https://github.com/wizi89/sop-recorder/pull/221#issuecomment-7708760046).

**Cause:** `.claude/hooks/cloud-setup.sh:43` runs `npm ci` only `if [ ! -d node_modules ]`, and line
51 prints "node_modules ready" either way. The sessions' `node_modules` predates `195d6db`, which added
`"@cogniclone/brand": "github:wizi89/cogniclone-brand#v0.3.0"` (`package.json:24`). A manual `npm ci`
(#177, #178, #197, #205, #210, #218) or `npm install --no-save` (#212, #215) fixed it. Runs that didn't
do that left vitest and Stryker to CI.

**Rule:** candidate: the hook reruns `npm ci` when `package-lock.json` differs from
`node_modules/.package-lock.json`, and says ready only when every dependency in `package.json` resolves
(e.g. `node_modules/@cogniclone/brand` exists).

---

## 2026-12-15 Parallel v0.22.0 PRs needed seven merge-only rework rounds

**Symptom:** on 2026-12-14 the owner asked seven times for "merge `origin/main` ... no behaviour change"
on PRs Review had passed: [#201](https://github.com/wizi89/sop-recorder/pull/201#issuecomment-7686585336),
[#199](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7687683153) (twice),
[#209](https://github.com/wizi89/sop-recorder/pull/209#issuecomment-7691011294),
[#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7692985324) (twice),
[#217](https://github.com/wizi89/sop-recorder/pull/217#issuecomment-7704397993). #220's retry was a merge
too. Each round was a full Implement run ([#180](https://github.com/wizi89/sop-recorder/issues/180#issuecomment-7686805327), [#173](https://github.com/wizi89/sop-recorder/issues/173#issuecomment-7688072235), [#209](https://github.com/wizi89/sop-recorder/pull/209#issuecomment-7691472532), [#214](https://github.com/wizi89/sop-recorder/issues/214#issuecomment-7693749230), [#199](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7693322799), [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7695424052), [#217](https://github.com/wizi89/sop-recorder/pull/217#issuecomment-7704763592), [#220](https://github.com/wizi89/sop-recorder/issues/220#issuecomment-7708541202))
plus a full Review ([#201](https://github.com/wizi89/sop-recorder/pull/201#issuecomment-7686919020), [#199](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7688206680), [#209](https://github.com/wizi89/sop-recorder/pull/209#issuecomment-7691623074), [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7693908119), [#199](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7693548202), [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7695669653), [#217](https://github.com/wizi89/sop-recorder/pull/217#issuecomment-7704952406)).
That is about 1.4M peak tokens. The merges were not mechanical:
- clippy found three missing-field errors that `git merge` did not report (#173);
- a doc comment's word changed meaning (`ended`, #199);
- main's code written against a union the branch narrowed was left behind (#209);
- hands-on items and PR body evidence went stale (#217, #216, #199);
- #181 merging under #202 turned an owner answer into a required change
  ([#202](https://github.com/wizi89/sop-recorder/pull/202#issuecomment-7682925745)).

**Cause:** about 17 PRs of one milestone ran in parallel within 27 hours and touched the same files. The
merges into `main` from 2026-12-13 12:00 changed `CHANGELOG.md` 15 times, `src/i18n/de.ts` 11,
`src-tauri/src/lib.rs` and `docs/ARCHITECTURE.md` 9 each. Blocked-by links carried only logical order,
not file overlap. One-way-door PRs waited hours for the owner's merge after hands-on tests: #201 passed
Review at 23:50 and merged at 04:20, after four siblings. Every PR adds its CHANGELOG line at the top of
the same `[Unreleased]` subsection, so any two parallel PRs conflict there
([#159](https://github.com/wizi89/sop-recorder/pull/159#issuecomment-7655208301),
[#220](https://github.com/wizi89/sop-recorder/issues/220#issuecomment-7708541202)).

**Rule:** candidate: a CHANGELOG scheme two parallel PRs cannot conflict on (e.g. one entry file per PR,
collected at release). Explore lists the open milestone PRs that touch the same code files and adds a
blocked-by for them. A merge-only refresh runs the full check set and a short diff-of-the-merge review,
not a fresh Implement and Review pair.

Pattern candidate: parallel factory PRs on shared files go stale while one-way-door PRs wait for the
owner, and each refresh costs a full Implement and Review pair.

---

## 2026-12-15 A PR that conflicts with `main` gets no CI, and Implement waited 45 minutes for it

**Symptom:** Implement saw no check runs on #221's `21ef6a1` for 45+ minutes, took Actions to be down
and set `agent:blocked`
([#220](https://github.com/wizi89/sop-recorder/issues/220#issuecomment-7708285817)). The retry found
`mergeable_state: dirty`, a CHANGELOG conflict with #219
([#220](https://github.com/wizi89/sop-recorder/issues/220#issuecomment-7708541202)). Review also found
#159 `dirty` ([#159](https://github.com/wizi89/sop-recorder/pull/159#issuecomment-7655208301)).

**Cause:** GitHub starts no `pull_request` runs for a PR that cannot be merged into its base, and the
station's CI wait polls only for check runs.

**Rule:** candidate: before waiting for CI, read `mergeable_state` from
`gh api repos/<repo>/pulls/<n>`. On `dirty`, merge `origin/main` first.

Pattern candidate: Implement waits for CI on a PR that conflicts with its base, where GitHub starts no
runs.

---

## 2026-12-15 Implement runs passed 150K tokens on tickets that span 20+ files

**Symptom:** these runs passed 150K peak tokens:
- [#185](https://github.com/wizi89/sop-recorder/issues/185#issuecomment-7688064963): 324K, 67 files, +823/-3462;
- [#179](https://github.com/wizi89/sop-recorder/issues/179#issuecomment-7681616657): 197K, 24 files, +1449;
- [#178](https://github.com/wizi89/sop-recorder/issues/178#issuecomment-7676968230): 184K, 22 files, +1152;
- [#177](https://github.com/wizi89/sop-recorder/issues/177#issuecomment-7675690010): 181K, 22 files, +867.

**Cause:** each went to Implement as one ticket:
- #185 switched on the recording file and removed the whole folder path in one PR, with four owner
  answers and a `ReviewScreen.tsx` block that no plan named;
- #179's Explore cut off slice 2 (#196), but slice 1 still spanned upload parts, guide folder, job
  record and contract;
- #178 and #177 each spanned Rust commands and the frontend.

The same runs also spent context on whole-module Stryker survivor lists, a manual `npm ci`, token-cap
split commits and cold builds (see the other 2026-12-15 entries).

**Rule:** candidate: Explore slices an issue whose plan touches more than about 15 files, or both
`src-tauri/` and `src/` with new behaviour on each side. Removing an old path is its own slice after the
switch.

Pattern candidate: Explore hands Implement tickets that span 20+ files, and the run passes 150K tokens.

---

## 2026-12-15 `scripts/mutation_diff.sh` lists survivors of whole modules, not of the changed lines

**Symptom:** runs had to filter `reports/mutation/mutation.json` by the diff by hand:
- 570 mutants for a one-string change, past the 120 s Bash timeout ([#130](https://github.com/wizi89/sop-recorder/issues/130#issuecomment-7495229159));
- 549 survivors ([#147](https://github.com/wizi89/sop-recorder/issues/147#issuecomment-7649805375));
- 359 ([#155](https://github.com/wizi89/sop-recorder/issues/155#issuecomment-7651841441));
- 487 ([#157](https://github.com/wizi89/sop-recorder/issues/157#issuecomment-7654873459));
- 628 ([#178](https://github.com/wizi89/sop-recorder/issues/178#issuecomment-7676968230));
- 496, about 7 minutes, for a rework ([#205](https://github.com/wizi89/sop-recorder/pull/205#issuecomment-7684588852));
- 287 lines of `LoginScreen.tsx` noise ([#210](https://github.com/wizi89/sop-recorder/issues/210#issuecomment-7690617089));
- 641 ([#212](https://github.com/wizi89/sop-recorder/issues/212#issuecomment-7690746140));
- 106 ([#218](https://github.com/wizi89/sop-recorder/issues/218#issuecomment-7706653207)).

**Cause:** Stryker mutates every changed file in full. Since #142 it also mutates every module a changed
test imports. A rework run mutates the whole PR diff against `main`, not its own commits.

**Rule:** candidate: the script prints only survivors on lines the diff changed (for a rework, the
rework's commits), with the full count on one summary line.

---

## 2026-12-15 A background `cargo test` compiled whatever the tree held when it got there

**Symptom:** cold cargo builds pass the 120 s foreground Bash timeout and move to the background
([#151](https://github.com/wizi89/sop-recorder/issues/151#issuecomment-7652185491), [#177](https://github.com/wizi89/sop-recorder/issues/177#issuecomment-7675690010), [#179](https://github.com/wizi89/sop-recorder/issues/179#issuecomment-7681616657), [#195](https://github.com/wizi89/sop-recorder/pull/195#issuecomment-7681746983), [#196](https://github.com/wizi89/sop-recorder/issues/196#issuecomment-7682837001), [#196](https://github.com/wizi89/sop-recorder/issues/196#issuecomment-7683205704), [#202](https://github.com/wizi89/sop-recorder/pull/202#issuecomment-7683317805), [#214](https://github.com/wizi89/sop-recorder/issues/214#issuecomment-7690970758)).
Four runs then got a wrong result:
- a red run compiled half-edited sources and showed a compile error ([#152](https://github.com/wizi89/sop-recorder/issues/152#issuecomment-7655063383));
- two red runs compiled after the fix was written and went green ([#198](https://github.com/wizi89/sop-recorder/issues/198#issuecomment-7685265372), [#217](https://github.com/wizi89/sop-recorder/pull/217#issuecomment-7692678004));
- a Review test written mid-run was reported as a failure ([#201](https://github.com/wizi89/sop-recorder/pull/201#issuecomment-7686919020)).

**Cause:** the run kept editing while the background build ran, and cargo compiles each file as it is
when the build reaches it.

**Rule:** candidate: warm the build first (`cargo test --lib --no-run`, background is fine). Then run red
and green in the foreground with a longer tool timeout, and don't edit `src-tauri/` while a test run is
in the background.

---

## 2026-12-15 Review's sub-agents share the station's checkout

**Symptom:** a Spec sub-agent reverted `entry.rs` to prove a test fails on the old rule while the
station's `cargo test --lib` ran. That run reported `410 passed; 1 failed`, and a Stop hook asked to
commit the temporary revert ([#144](https://github.com/wizi89/sop-recorder/pull/144#issuecomment-7599203319)).
Another Spec sub-agent ran `cargo test` on the station's half-written fix and reported it red
([#191](https://github.com/wizi89/sop-recorder/pull/191#issuecomment-7674780551)).

**Cause:** `code-review` starts its sub-agents in the station's worktree, and nothing stops one from
editing files or running tests while the station edits.

**Rule:** candidate: Review's sub-agents only read. A sub-agent that must revert code to prove a test
does it in its own worktree under `.claude/worktrees/`.

Pattern candidate: sub-agents and parallel runs share one checkout, so one's temporary edits land in
another's test run.

---

## 2026-12-15 Station skill steps that fail or mislead in a cloud session

**Symptom:**
- `git rev-parse --short HEAD origin/main` fails with "Needed a single revision"
  ([#201](https://github.com/wizi89/sop-recorder/pull/201#issuecomment-7682917793), [#185](https://github.com/wizi89/sop-recorder/issues/185#issuecomment-7687623017), [#199](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7688206680), [#217](https://github.com/wizi89/sop-recorder/pull/217#issuecomment-7692097798), [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7695669653)).
- The auto-mode classifier refuses `git reset --hard origin/<branch>` at checkout
  ([#200](https://github.com/wizi89/sop-recorder/pull/200#issuecomment-7682785464), [#205](https://github.com/wizi89/sop-recorder/pull/205#issuecomment-7684646107), [#206](https://github.com/wizi89/sop-recorder/pull/206#issuecomment-7686016960), [#201](https://github.com/wizi89/sop-recorder/pull/201#issuecomment-7686919020), [#209](https://github.com/wizi89/sop-recorder/pull/209#issuecomment-7691623074), [#217](https://github.com/wizi89/sop-recorder/pull/217#issuecomment-7692859420)).
- The skill says REST cannot take a PR out of draft, so four runs left "owner: mark ready"
  ([#191](https://github.com/wizi89/sop-recorder/pull/191#issuecomment-7674780551), [#195](https://github.com/wizi89/sop-recorder/pull/195#issuecomment-7681746983), [#202](https://github.com/wizi89/sop-recorder/pull/202#issuecomment-7682925745), [#206](https://github.com/wizi89/sop-recorder/pull/206#issuecomment-7685014153)).
  Two runs did it through REST `pulls/<n>/ccr/ready_for_review`
  ([#199](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7682517682), [#219](https://github.com/wizi89/sop-recorder/pull/219#issuecomment-7706722716)).
- `code-review` asks to paste the standards (36 kB) into sub-agent prompts, which can read them from
  the repo ([#148](https://github.com/wizi89/sop-recorder/pull/148#issuecomment-7594983123), [#153](https://github.com/wizi89/sop-recorder/pull/153#issuecomment-7649909978), [#217](https://github.com/wizi89/sop-recorder/pull/217#issuecomment-7692097798), [#221](https://github.com/wizi89/sop-recorder/pull/221#issuecomment-7708760046)).
- On a rework, removing `owner-merge` returns 404 when the PR doesn't carry it
  ([#173](https://github.com/wizi89/sop-recorder/issues/173#issuecomment-7688072235), [#199](https://github.com/wizi89/sop-recorder/pull/199#issuecomment-7693322799), [#216](https://github.com/wizi89/sop-recorder/pull/216#issuecomment-7695424052)).
  A clean merge commit runs no pre-commit, so the Hooks line has nothing to quote (#216).

**Cause:** the vendored station skills' text:
- the Review "Reviewed" line asks for two shas, and runs pass both to one `rev-parse --short`;
- the mark-ready step says GraphQL only;
- `code-review` assumes sub-agents have no file access;
- Implement removes `owner-merge` unconditionally.

**Rule:** candidate:
- one `rev-parse` per sha;
- check out with `git checkout -B <branch> origin/<branch>`;
- mark ready through `ccr/ready_for_review`, falling back to "owner: mark ready";
- point sub-agents at the standards files;
- remove a label only when the PR carries it;
- a merge-only rework quotes the merge's check run instead of hook output.

Pattern candidate: the Review skill's git and mark-ready steps fail in cloud sessions, and `code-review`
pastes standards that sub-agents can read.

---

## 2026-12-15 Check scripts report a failure when cargo-deny or zizmor is missing

**Symptom:** in cloud sessions, also on `main`, `scripts/check_dep_gates.sh` prints "FAIL: cargo-deny no
longer reports RUSTSEC-2021-0003 on its fixture" and `check_zizmor.sh` fails the same way
([#210](https://github.com/wizi89/sop-recorder/issues/210#issuecomment-7690617089), [#211](https://github.com/wizi89/sop-recorder/pull/211#issuecomment-7690894416), [#213](https://github.com/wizi89/sop-recorder/issues/213#issuecomment-7691724637), [#220](https://github.com/wizi89/sop-recorder/issues/220#issuecomment-7708285817)).
Explore checked new crates' licences by reading them against `deny.toml`
([#176](https://github.com/wizi89/sop-recorder/issues/176#issuecomment-7672539220)).

**Cause:** the self-test in `scripts/check_dep_gates.sh:36` greps the tool's output for the fixture's
advisory. A missing tool gives empty output, which reads as "no longer reports".

**Rule:** candidate: each script checks `command -v` first and says "cargo-deny not installed; CI runs
this gate", or the cloud setup hook installs both tools.

---

## 2026-12-15 Source-scanning guards trip on names, not behaviour

**Symptom:** each of these cost a round:
- `scripts/check_glossary_terms.py` read the test name `list_recordings_…` (then "lists") as the
  avoided name of the Recordings screen ([#200](https://github.com/wizi89/sop-recorder/pull/200#issuecomment-7682610303),
  [#200](https://github.com/wizi89/sop-recorder/pull/200#issuecomment-7682785464));
- `state::tests::no_lock_panics_on_a_poisoned_mutex` failed on `.lock().unwrap()` in a new test
  ([#129](https://github.com/wizi89/sop-recorder/issues/129#issuecomment-7490392623),
  [#194](https://github.com/wizi89/sop-recorder/pull/194#issuecomment-7677213990));
- Semgrep `direct-unlisten-call` flagged a destructured function named `stop` that is not an unlisten
  ([#197](https://github.com/wizi89/sop-recorder/issues/197#issuecomment-7683722623));
- `the_capture_callback_never_rereads_the_settings` fails on the word `store` anywhere in the capture
  callback ([#177](https://github.com/wizi89/sop-recorder/issues/177#issuecomment-7675690010)).

**Cause:** the guards match text. The glossary check turns `_` into spaces, and the mutex guard
(`src-tauri/src/state.rs:81`) also scans test files.

**Rule:** candidate: the glossary check skips identifiers (snake_case words). Each guard's failure
message says what it matches and how to comply. CODING_STANDARDS says that tests count for the mutex
guard.

---

## 2026-12-15 Tests that mock `invoke` in call order break when a command call is added

**Symptom:** `useRecorderFile` tests broke on a new command call
([#197](https://github.com/wizi89/sop-recorder/issues/197#issuecomment-7683722623)), and
`useRecorder.test.ts` `mockResolvedValueOnce` chains broke silently once an extra
`set_recording_under_review` invoke ran
([#185](https://github.com/wizi89/sop-recorder/issues/185#issuecomment-7688064963)). A test that answered
`recording_steps` synchronously timed out after the lock moved
([#204](https://github.com/wizi89/sop-recorder/pull/204#issuecomment-7683872291)).

**Cause:** a `mockResolvedValueOnce` chain answers by position, not by command name.

**Rule:** frontend tests mock `invoke` through `src/test/mockCommands.ts`, which answers by command
name, not through call-order chains.

---

## 2026-12-15 The door path list is behind ADR-0007

**Symptom:** `capture/unrecorded.rs` is a door path by ADR-0007 and #177, but it is missing from
`AGENTS.md` and `.github/workflows/one-way-door.yml`
([#177](https://github.com/wizi89/sop-recorder/issues/177#issuecomment-7675338398),
[#185](https://github.com/wizi89/sop-recorder/issues/185#issuecomment-7687623017)), so #193's label was set
by hand ([#193](https://github.com/wizi89/sop-recorder/pull/193#issuecomment-7675815118)). Explore called
deleting recordings two-way, and Implement made it one-way by the `pr` skill's Merge Danger
([#178](https://github.com/wizi89/sop-recorder/issues/178#issuecomment-7676968230),
[#198](https://github.com/wizi89/sop-recorder/issues/198#issuecomment-7684358009)). The retention sweep
and `delete_recording_in` are on neither list
([#206](https://github.com/wizi89/sop-recorder/pull/206#issuecomment-7685014153)).

**Cause:** the lists in `AGENTS.md` and `one-way-door.yml` were not updated when ADR-0007 named new door
paths, so the label depends on an agent reading the meaning.

**Rule:** candidate: an ADR that names a door path updates both lists in the same PR (owner-owned files);
code that deletes user data automatically is a door path.

---

## 2026-12-15 Explore plans missed code that pinned the old behaviour

**Symptom:** `ReviewScreen.tsx` still blocked "Generieren" for every recording file, with a comment
naming the closed #179. Neither the explore report nor the plan named it
([#185](https://github.com/wizi89/sop-recorder/issues/185#issuecomment-7688064963)).
`e2e/single-instance.e2e.ts` pinned "close quits", which cost a red CI round because e2e runs only on
Windows CI. The plan's `lib.rs:241` line did not match the code
([#213](https://github.com/wizi89/sop-recorder/issues/213#issuecomment-7691724637)).

**Cause:** the explore leftover grep covered `src/` and `src-tauri/src/` code paths, not `e2e/` or
comments that gate behaviour on another issue.

**Rule:** candidate: Explore's leftover grep for a behaviour change also covers `e2e/` and comments that
name the issue or the old behaviour.

---

## 2026-12-15 Windows-only Rust is first compiled by CI

**Symptom:** `cargo check --target x86_64-pc-windows-msvc` fails in `ring`'s build script ("GNU
compiler is not supported for this target") in cloud sessions, so the Windows code was first built by
CI's Windows leg
([#129](https://github.com/wizi89/sop-recorder/issues/129#issuecomment-7490392623), [#144](https://github.com/wizi89/sop-recorder/pull/144#issuecomment-7490608909), [#177](https://github.com/wizi89/sop-recorder/issues/177#issuecomment-7675690010)).

**Cause:** the Linux session has no MSVC toolchain, and `ring` refuses to build with GCC for the MSVC
target.

**Rule:** candidate: push a Windows-only change early, so CI's Windows leg runs while the rest is
built, and say in the report that Windows code was checked only by CI.

---

## 2026-12-14 `Processing` doesn't mean a Stop is running

**Symptom:** "Beenden" in the tray right after Stop quit before the in-flight captures and the
Stop were written ([#217](https://github.com/wizi89/sop-recorder/pull/217)).

**Cause:** `stop_recording_inner` sets `RecordingStatus::Processing` before it drains the
in-flight captures, and `Processing` also covers the whole guide generation, so the status can't
tell "stopping" from "generating".

**Rule:** to know whether a Stop is running, read `AppState::stopping` (set under the status lock,
cleared when the Stop returns), not the status.

---

## 2026-12-14 Three rules a review looked for and didn't find

**Symptom:** the review of [#217](https://github.com/wizi89/sop-recorder/pull/217) had no rule to
check three things against.

**Cause:** no rule covers them yet:
- where native UI text lives (tray menu, toast): F2 in `CODING_STANDARDS.md` covers only
  `t()`/`de.ts`;
- whether a new domain term (here "tray icon", "close-to-tray hint") goes into `GLOSSARY.md` in
  the same PR;
- discarded window errors: `let _ = window.hide();` after `prevent_close()` leaves X doing
  nothing, with no log line, if `hide()` fails.

**Rule:** open; drain into `CODING_STANDARDS.md` / `GLOSSARY.md` follow-ups.

---

## 2026-12-13 A 429 upload is not retried and a 401 upload gets no second token refresh

**Symptom:** found while writing a test for `is_retryable` in `src-tauri/src/network/upload.rs`
([#173](https://github.com/wizi89/sop-recorder/issues/173)): an upload error for a 429 counts as
non-retryable, and the second token refresh in `commands/generate.rs` (`e.contains("(401)")`) never
runs.

**Cause:** the error text is built with `reqwest::StatusCode`'s `Display`, which prints
`429 Too Many Requests`, so the text holds `(429 Too Many Requests)`, never `(429)` or `(401)`.
Both checks match `(429)` and `(401)`.

**Rule:** match on the status code, not on its text. Built in
[#228](https://github.com/wizi89/sop-recorder/issues/228): `upload_multipart` returns a typed
`UploadError` that carries the `StatusCode`; `is_retryable` and `upload_refreshing_once` decide on
the code, and its `Display` keeps the text the person sees.

---

## 2026-12-06 Moving a file with a pinned test vector turns the glossary check red

**Symptom:** moving a test file that holds a pinned test vector (a byte string that contains an
avoided glossary term) turned the glossary check red although no text changed
([#106](https://github.com/wizi89/sop-recorder/issues/106#issuecomment-7144978069)).

**Cause:** the baseline of `scripts/check_glossary_terms.py` is keyed by file path, so a move reads
as a new hit.

**Rule:** after a move, run the check with `--update` in the same commit; the PR body says so.

---

## 2026-11-25 Out-of-context foreground events can arrive after a later switch

**Symptom:** Alt+Tab to an app run as administrator: the watch logs it in front, then ends the
visit about 1.5 ms later while the window stays in front for seconds, so no bar hint and no limbo
row ([#108](https://github.com/wizi89/sop-recorder/issues/108)).

**Cause:** `EVENT_SYSTEM_FOREGROUND` hooked with `WINEVENT_OUTOFCONTEXT` is delivered
asynchronously. The event for the Alt+Tab switcher can land after the one for the window that
replaced it, and the watch classified the event's `hwnd`.

**Rule:** a foreground event decides from `GetForegroundWindow()`, the event's `hwnd` only when
nothing is in front (`deciding_window` in `capture/unrecorded.rs`).

---

## 2026-11-25 An error report id from the webview becomes a file path unchecked

Graduated: `Queue::path_of` in `src-tauri/src/error_reports/queue.rs` accepts only the canonical
UUID `ErrorReport::new` produces; its test is in `error_reports/queue/tests.rs`.

---

## 2026-11-23 Review rules wanted more than once are still missing from CODING_STANDARDS.md

Moved: the wanted rules are in "Not yet a rule" in `CODING_STANDARDS.md`.

Pattern candidate: Review's verdict lists the rules it wanted, and nothing copies them into the
repo's "Not yet a rule", so the owner never sees them to promote.

---

## 2026-11-23 Issues written from a PR review cite line numbers that have moved

**Symptom:** Explore on follow-up issues found the cited lines elsewhere and the cited spec gone:
[#56](https://github.com/wizi89/sop-recorder/issues/56#issuecomment-7075504788) (lines from PR #40's
head, code since split out of `screenshot.rs`), [#58](https://github.com/wizi89/sop-recorder/issues/58#issuecomment-7075512440)
(lines from PR #39's head, spec removed with OpenSpec in #73),
[#59](https://github.com/wizi89/sop-recorder/issues/59#issuecomment-7093669844) (cites a `tasks.md`
and a checklist item that are not in the repo, and names two parsers where there are three).

**Cause:** the issues were written from the review thread, whose line numbers belong to the PR
head, not to `main`.

**Rule:** an issue cites `path:line` at a `main` SHA it names, and quotes what it relies on
instead of pointing at a PR body or a removed spec.

Pattern candidate: issues written from a PR review cite the PR head's lines, not `main`'s.

---

## 2026-11-23 `scripts/mutation_diff.sh` says nothing on a test-only branch

**Symptom:** a PR that only adds tests to kill survivors got "No change in a `src/` module." from
the mutation script, so its acceptance criterion needed a hand-run `npx stryker run --mutate
<module>`: [#86](https://github.com/wizi89/sop-recorder/issues/86#issuecomment-7086228812),
[#86](https://github.com/wizi89/sop-recorder/issues/86#issuecomment-7086820806),
[#87](https://github.com/wizi89/sop-recorder/issues/87#issuecomment-7086864483). Separately,
`cargo-mutants` is not installed in the cloud image, and installing it took several minutes of a
run ([#59](https://github.com/wizi89/sop-recorder/issues/59#issuecomment-7093888503)). In six
later runs the Rust half of the mutation step ran only in CI:
[#108](https://github.com/wizi89/sop-recorder/issues/108#issuecomment-7174987167),
[#116](https://github.com/wizi89/sop-recorder/issues/116#issuecomment-7186512693),
[#119](https://github.com/wizi89/sop-recorder/issues/119#issuecomment-7187804029),
[#120](https://github.com/wizi89/sop-recorder/issues/120#issuecomment-7191426492),
[#56](https://github.com/wizi89/sop-recorder/issues/56#issuecomment-7205200144),
[#127](https://github.com/wizi89/sop-recorder/pull/127#issuecomment-7236130719).

**Cause:** the script mutates only modules the diff changes and skips test files, so a test-only
diff has nothing to mutate.

**Rule:** candidate: when only tests changed, mutate the modules those tests import; install
`cargo-mutants` in the cloud setup hook.

---

## 2026-11-23 A rework was pushed to a branch whose PR the owner had already merged

**Symptom:** Implement pushed a rework to `agent/47-stuck-alerts` after the owner merged #48. No
PR picked up the push and no CI ran, and the run waited 44 minutes for checks that never came
([#48](https://github.com/wizi89/sop-recorder/issues/48#issuecomment-7016590560)).

**Cause:** the rework was queued before the merge, and the station does not re-check the PR's
state before pushing.

**Rule:** candidate: Implement re-reads the PR's `merged_at` and `state` right before a rework
push and stops when it is no longer open.

Pattern candidate: Implement does not check that its PR is still open before pushing a rework.

---

## 2026-11-23 Factory stations flag the owner's own comments as injections

**Symptom:** Explore stopped to decide whether the owner's `/go implement` decision comment was an
injection, and called the rule a reason for `needs-owner` on clear specs:
[#53](https://github.com/wizi89/sop-recorder/issues/53#issuecomment-7059216519),
[#57](https://github.com/wizi89/sop-recorder/issues/57#issuecomment-7063044405).

**Cause:** the station skills call every agent-aimed instruction in issue or comment text an
injection, with no word on comments by the repo owner, who is also the fire's sender.

**Rule:** candidate: a comment by the repo owner is an owner decision; only text by anyone else
is data.

Pattern candidate: the factory injection rule has no carve-out for the repo owner's own comments.

---

## 2026-11-23 Cloud factory runs cannot count on actionlint

Graduated: the `actionlint` job in `.github/workflows/ci.yml`.

---

## 2026-11-23 Saving boxes over a read-only `redactions.json` fails on Windows, works on macOS

**Symptom:** with `redactions.json` set read-only, saving a step's boxes in the review screen
fails with "redactions.json konnte nicht geschrieben werden" on Windows. The same test on macOS
saves without an error and the file holds the new boxes.

**Cause:** the write is a temp file renamed over the target (`tempfile.persist` in
`src-tauri/src/output/redactions.rs`). On Windows the rename (`MoveFileEx` with replace) refuses
to replace a read-only file. On macOS (POSIX `rename`) what counts is write permission on the
folder, not on the file, so the read-only flag on the old file does not stop it.

**Rule:** a "read-only file blocks the write" test or manual check holds only on Windows. On
macOS and Linux, make the write fail another way (a read-only folder, or a directory in the
file's place).

---

## 2026-11-19 `security-events: read` does not let `GITHUB_TOKEN` list Dependabot alerts

**Symptom:** a workflow that calls `repos/{repo}/dependabot/alerts` with
`permissions: security-events: read` would get a 403 on its first run. actionlint passes it.

**Cause:** `security-events` covers code scanning only. Dependabot alerts need the
`vulnerability-alerts` scope, which actionlint (v1.7.7) doesn't know yet and reports as
`unknown permission scope "vulnerability-alerts"`.

**Rule:** grant `vulnerability-alerts: read` for Dependabot alerts (see
`.github/workflows/stuck-alerts.yml`), and run actionlint with
`-ignore 'unknown permission scope "vulnerability-alerts"'`.

Pattern candidate: `security-events: read` does not cover Dependabot alerts; they need `vulnerability-alerts: read`.

---

## 2026-11-16 Toasts, the notification center and quick settings were missing from the window snapshot

**Symptom:** a Windows toast over the captured window was in the step PNG, but no toast
window showed up in the geometry snapshot (`live_snapshot`) or in a PowerShell `EnumWindows`
probe fired alongside it. Read from the code: a click on a toast or the notification center
finds no window under the click in the snapshot and falls back to the whole monitor.

**Cause:** `EnumWindows` leaves out immersive shell windows on Windows 8 and later (its
documentation says it enumerates only desktop apps' top-level windows). The toast host
(`ShellExperienceHost.exe`, class `Windows.UI.Core.CoreWindow`, ex style
`WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP`), the notification center and quick settings
(`ShellHost.exe`, `ControlCenterWindow`) are such windows. They are ordinary DWM-composed
windows, so a GDI screen grab contains them. Walking the top-level list with
`FindWindowExW(NULL, prev, NULL, NULL)` returns them (329 windows against 262 from
`EnumWindows` on Windows 11 build 26300). The toast host window is never destroyed: at rest
it is visible but cloaked (`DWMWA_CLOAKED = 2`) with a zero-height rect; on a toast it
uncloaks, and 0.25 to 0.7 s later its rect grows and pixels appear. `GetWindowRect` then
encloses every drawn pixel, plus about 24 px of transparent margin.

**Rule:** take z-ordered window lists from `FindWindowExW` (`capture/geometry.rs`), not
`EnumWindows`. Filter on visible, not cloaked and a non-empty rect, never on localized
titles. The walk ends early if the window it continues from closes; retry it.

---

## 2026-11-14 `npm test` ran hundreds of extra, failing tests from agent worktrees

**Symptom:** `npm test` reported 65 test files and 112 failures, all under
`.claude/worktrees/<name>/src/...`, while the repo's own 21 files passed.

**Cause:** vitest does not read `.gitignore`. Its default `exclude` covers `node_modules` and
`.git` only, so every worktree checkout under `.claude/worktrees/` is collected as well, each
against its own stale `node_modules`.

**Rule:** keep `.claude/worktrees/**` in `exclude` in `vitest.config.ts`. A tool that walks the
tree (test runner, linter, formatter) needs the worktrees excluded in its own config.

Pattern candidate: tools that walk the tree collect `.claude/worktrees/` checkouts unless their config excludes them.

---

## 2026-11-02 The first e2e test failed with "never opened its DevTools port (9333)"

**Symptom:** on CI only the first test of the run fails, 30 s after launch, before any UI
step; the other six launch the same exe and pass. A rerun of the job passes.

**Cause:** the CI runners' first WebView2 start got slow. The same `main` commit took 6 to
12 s for its first test on 2026-10-31 and 35.6 s when rerun on 2026-11-02. The wait was 30 s.

**Rule:** `e2e/app.ts` waits 60 s for the DevTools port, and the test timeout is 90 s. If the
first test fails here again, rerun `main`'s last green e2e job before blaming the branch.

---

## 2026-11-01 LNK1318 "Unerwarteter PDB-Fehler: LIMIT (12)" was a full disk

A debug `cargo build` on Windows failed to link with `LNK1318 ... LIMIT (12)` on
`cogniclone_recorder.pdb`. That message reads like a PDB size or record limit, and the timing
pointed the same way (new `windows` crate features had just been added), so the first fix tried
was a larger `/PDBPAGESIZE`. The next build failed earlier with `os error 112` (disk full): D: had
0.22 GB left, because the main checkout's `src-tauri/target` had grown to 70 GB. After `cargo
clean` there, the original build linked unchanged.

**Rule:** on LNK1318 or any odd linker error, check free space on the build drive first
(`Get-PSDrive D`). Each worktree has its own `target/` (about 9 GB here), and the main checkout's
grows without bound; `cargo clean` in an idle checkout is the fix, not a linker flag.

Pattern candidate: LNK1318 "LIMIT (12)" from the MSVC linker means a full disk, not a PDB limit.

## 2026-11-01 A process that is not per-monitor DPI aware gets masks beside the field

Graduated: `src-tauri/src/capture/uia.rs` (the UIA client refuses to run without per-monitor
DPI awareness).
