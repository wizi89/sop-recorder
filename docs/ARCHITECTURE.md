# Architecture

As of 0.19.2 (2026-10-24). For humans and AI agents working on this repo. The generation server and web app are a separate, private codebase; this page covers only what the recorder does and what it sends.

## In one paragraph

A Tauri v2 app: Rust does capture, audio, input hooks, sign-in and networking; a React 19 + TypeScript frontend (German UI) drives it through Tauri commands. A recording is one recording file (SQLite) in the app's data folder: its steps (screenshot and metadata), its narration in chunks, its boxes and its job (ADR-0007). On **Generate**, the recording is uploaded in one request to the CogniClone API, the server queues the job and the app follows it, and the finished guide is saved into the recording's guide folder in the output folder as `guide.md`, `guide.pdf` and its images in `bilder/`. Windows and macOS are supported; Linux does not build (the `keyring` dependency is declared for Windows and macOS only).

## Modules

| Path | Role |
|------|------|
| `src-tauri/src/lib.rs` | Startup: backend flags, logging, panic hook, plugins, the list of registered commands |
| `capture/input_hooks.rs` | Global input: left-click and Return become steps. Windows via `rdev`, macOS via an event tap. Double-clicks on one pixel are deduplicated |
| `capture/screenshot.rs` | Captures a step in two phases: reads the clicked monitor and crops it to the capture area, then masks, draws a ring marker, scales to at most 1920x1080 and encodes the PNG |
| `capture/window_area.rs` | Pure geometry: the active window area (foreground window, its owner, popups under the click), which windows are visible in it |
| `capture/geometry.rs` | Windows only: the window snapshot (`FindWindowExW` walk, DWM bounds) taken before and after each pixel read |
| `capture/password_check.rs` | The password check: cached and fresh field queries per window within one budget (the cache as it was at the step's click or Return), a warm-up of every checked window right after each step and again 1.5 s after it, a warm-up of the foreground window once its page stops changing, and every case that flags a step (a window that never takes focus is not held to "checked twice") |
| `capture/unrecorded.rs` | Unrecorded windows: on Windows, a foreground and desktop-switch watch notes when an app with more rights than the recorder (or the security prompt) is in front; the visits go to the recording file for the review screen's limbos and are never uploaded |
| `capture/uia.rs` | Windows only: UI Automation query for `IsPassword` fields, and the focus, foreground, show, restore, move/resize-end and foreground page-change events that warm the check up |
| `capture/audio.rs` | Microphone to 16 kHz mono via `cpal`, in one-second chunks into the recording file, level meter, "no sound" warning |
| `capture/permits.rs` | Buffer slots (2 to 6 by monitor size, about 100 MB in total) and capture permits that serialise pixel reads |
| `recording_bar.rs` | The recording bar's window: built at startup, shown in the work area's corner with its click region reported to the input hook, hidden from captures, follows clicks to another monitor on Windows |
| `commands/*` | Tauri commands: recording, generate, auth, settings, pipelines, quota, glossary, permissions, window, updater, error_reports |
| `network/*` | HTTP: `auth` (sign-in, refresh, keyring), `loopback` (browser sign-in callback), `upload`, `sse`, `jobs` (result polling), `quota`, `pipelines`, `glossary` (org glossary), `reports` |
| `output/*` | `guide.md`, the guide folder (`guide_folder.rs`), per-step metadata (`step_meta.rs`), and `job.json`, read and written only to follow a job handed off from an old recording folder before the update (`job.rs`) |
| `store/*` | The recording file (ADR-0007): `recordings/<id>.sqlite` in the data folder, its pragmas and schema version (`open`), the one writer thread per recording that owns the connection (`Writer`), the read side (`read`). Every recording writes to it (`commands/recording/sink.rs`, the audio and unrecorded-window sinks). The review screen reads and edits it by the recording's id (`commands/review_file.rs`), and Generate reads it (`commands/generate/from_file.rs`) |
| `commands/review_file.rs` | What the review screen reads and changes before upload, by the recording's id and a step number: steps with their capture records, screenshots, limbos, boxes, step deletion (one transaction) and deleting the file ("Verwerfen") |
| `error_reports.rs` + `error_reports/` | Consent-first error reports: collection, log scrubber, panic hook, on-disk queue |
| `config.rs`, `runtime_config.rs` | Backend URLs; override via `--local/--staging/--production`, env vars, or `%APPDATA%\CogniClone\config.toml` |
| `src/App.tsx` | Picks the screen: login, permissions, recorder, review |
| `src/hooks/useRecorder.ts` | Frontend state machine: idle, recording, review, processing, done, error, pii_blocked, rate_limited |
| `src/components/RecordingBar.tsx` | The always-on-top recording bar (its own window) |
| `src/lib/redactionGeometry.ts` | Maps review-screen boxes between display pixels and saved-image pixels |

## Life of a recording

1. **Start** (`commands/recording.rs`): creates a new recording file in the data folder (nothing goes to the output folder until a guide is generated), hides the app's own windows from capture, starts audio and input hooks.
2. **Each click or Return**: a capture thread takes a window snapshot, reads the monitor's pixels, takes a second snapshot and crops to the capture area (the active window by default, the whole monitor in "Ganzer Bildschirm" mode). It then runs the password check, fills password fields black in memory, and writes the masked PNG and its metadata (timestamp, click position, trigger, marker box, `capture_scope`, `password_check`, and `window_list_partial` when the window list left out shell windows or may have missed a window) into the recording file in one transaction. No unmasked image is written. The UI is told whether it succeeded. **Undo** deletes the last step. Capture area and masking are Windows only; macOS captures the monitor without masking.
3. **Stop**: hooks and audio stop, in-flight captures get up to 15 s, the Stop time goes into the recording file, and the review screen opens on that file. "Verwerfen" there, and "Abbrechen" on the recording bar, delete the file for good. A recording stopped but never generated is not asked about at start; the start screen's hint leads to the Aufnahmen page, and retention deletes it 30 days after Stop. Steps whose password check was not confirmed (`flagged`, `unknown`) or that fell back to the monitor or came from a partial window list (with masking on or off) carry a "Prüfen" mark, and Generate needs one confirmation tick. On the review screen the user can draw boxes to black out (saved in the recording file, burned into the uploaded copy and the guide's images only; the screenshots in the file stay the originals) and delete steps (the other steps keep their numbers).
4. **Generate** (`commands/generate.rs`): reads the recording file (`commands/generate/from_file.rs`): the narration chunks become the WAV (one second of silence without chunks), and each step's screenshot gets its boxes burned in. It refreshes the session and uploads everything to `POST /generate` with `Prefer: respond-async` and the send's upload key as `Idempotency-Key` (3 retries, one re-auth on 401, all with the same key; a `202` without a job id is retried too). The recording file stores the key before the first request and clears it once the send's job completes or fails or a redaction or step deletion changes what is sent, so a re-send of a send that got no job id carries the same key. On `202` the job is handed off: it is recorded in the file (`commands/generate/file_job.rs`; an older job's end never overwrites a newer hand-off), the app is ready for the next recording at once, and a background task polls `GET /generate/{id}/result`. A job still `processing` when the app closed is followed again at the next start (`commands/generate/catch_up.rs`). A server that answers with the SSE stream instead is read as before; if the stream drops, the app polls. Either way the guide goes into the recording's guide folder `YYYY-MM-DD HH-MM <title>` in the output folder (`output/guide_folder.rs`) as `guide.md` plus the PDF the server rendered (a missing PDF does not fail the guide), with `bilder/`: each remaining step's screenshot with its boxes burned in (a step whose boxes cannot be applied is left out), and the image links in `guide.md` rewritten to point there (`commands/generate/bilder.rs`). Generating again writes `guide.md` and `bilder/` anew, so edits made in `guide.md` are overwritten. While the file's job runs (`queued` or `processing`, not marked `ended` on the job row, handed off within the last week and at most an hour ahead of the clock), the review screen, its edits and "Verwerfen" are refused (`review_file::job_runs`); the recordings screen shows "in Bearbeitung" by the same rule.
   For this release only, a job handed off from an old recording folder before the update is still followed through its `job.json` (`commands/generate/handoff.rs`), and its guide is saved into that folder; nothing else in an old folder is read, written, moved or deleted. A recording left unfinished in an old folder is no longer offered and cannot be generated.
5. **Result**: "Ordner öffnen" opens the guide folder. "Erneut senden" on the Aufnahmen page generates a recording again.

## Sign-in

Browser sign-in with PKCE: a loopback listener on `127.0.0.1:<random port>`, the browser opens `{webapp}/desktop/authorize`, the code is exchanged at `POST /auth/desktop/exchange`. The refresh token lives in the OS keychain (service `cogniclone`, `cogniclone-dev` for dev builds). The in-app password form (`POST /auth/signin`) stays as a second way in; a failed browser sign-in creates an error report (under the user's report setting). Decision: [ADR 0006](./adr/0006-browser-sign-in-over-loopback.md).

## What leaves the machine

| When | What | Where |
|------|------|-------|
| Generate | The narration as one WAV, every screenshot PNG not deleted on the review screen (cropped and masked as captured, with the review screen's boxes burned in), title, pipeline choice and generation model, per-step timestamp, click position, trigger type, marker box, capture scope (`capture_scope`) and password check outcome (`password_check`), whether the step's window list was partial (`window_list_partial`, only when it was), per-recording counts of capture scopes (`capture_scopes`) and password check outcomes (`password_checks`), and how many steps came from a partial window list (`partial_window_lists`), and the send's upload key (a random UUID, `Idempotency-Key`) | `POST /generate` |
| Sign-in, refresh | Auth code / refresh token | `/auth/*` |
| App start, review screen | Nothing but the session token | `/quota`, `/pipelines` |
| Settings window, Wörterbuch page | Nothing but the session token | `GET /org/glossary` |
| After a hand-off, until the job ends | Nothing but the session token and the job id | `GET /generate/{job_id}/result` |
| App start, signed in, a handed-off job not yet ended | Nothing but the session token (and the job id for the result) | `GET /generate/incomplete`, `GET /generate/{job_id}/result` |
| After generating | Nothing but the session token | `GET /guides/{guide_id}/export/guide.pdf` (the result's `pdf_url`) |
| Error report, only with consent | Scrubbed log tail (emails, secrets, paths, guide titles in folder names and recording ids removed), a subset of settings | `/client-reports` |
| Update check | Nothing personal | GitHub Releases `latest.json` |

Every request to the API above also carries the recorder version, as `X-Recorder-Version: <version>`
and `User-Agent: CogniClone-Recorder/<version>` (`network/client.rs`), and nothing else about the
machine or the user. "Nothing but the session token" means: and that version.

Not captured: typed text (only the Return key is detected), UI element names, other mouse buttons, scrolling, and any click or Return in an unrecorded window (an app with more rights than the recorder, an installer, the security prompt); the review screen shows where (kept in the recording file, app names only, never uploaded). Nothing is sent while recording.

On Windows, screenshots show the active window by default, and password fields that UI Automation reports (`IsPassword`) are blacked out before the PNG is encoded. Windows of other apps drawn over the area (notifications, the notification center, quick settings, always-on-top windows, other processes' context menus, taskbar previews) are blacked out where they overlap it; click-through overlays and the window the click lands on stay visible. A field a "show password" toggle has switched to plain text is not a password field to UI Automation and is not masked. Not done on the client today: blurring, and any masking on macOS (there, screenshots show the whole clicked monitor). The server searches the transcript and the screen text for certain kinds of personal data (not names or postal addresses) and refuses to generate when it finds one; that check can be switched off in Settings. What it finds and what it does not: [PRIVACY.md](./PRIVACY.md#was-geprüft-wird-und-was-nicht).

The same for users, in German: [PRIVACY.md](./PRIVACY.md).

## Known gaps

Tracked here until fixed:

- Generate waits for in-flight captures without a deadline (`generate.rs:135`).
- Any failed session refresh, including a server 5xx, signs the user out (`network/auth.rs:418-421`).
- The upload is built in memory as one request with a 300 s timeout.
- A missing or failing microphone fails the whole recording.

## Working on it

Commands, tests and release flow: [README](../README.md). Behaviour that surprised us: [FINDINGS.md](./FINDINGS.md). Domain terms: [GLOSSARY.md](../GLOSSARY.md). Decisions: [docs/adr/](./adr/). CI runs vitest, `cargo test --lib`, `cargo fmt --check`, `clippy -D warnings`, `tsc` and Biome's format check on Windows and macOS; keep all of them green.
