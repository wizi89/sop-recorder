# Server contract

The wire format between the recorder and its server: the endpoints, fields and SSE events this app
uses, as the client sees them. Both sides follow this file. It describes the wire only, not how the
server is built.

## Base URLs

From `src-tauri/src/config.rs:1-6`. The upload target setting picks the environment; a runtime
config `api_url` overrides the API base.

| Environment | API (`API_URL_*`)                 | Web app (`WEBAPP_URL_*`)         |
|-------------|-----------------------------------|----------------------------------|
| Production  | `https://api.wizimate.com`        | `https://app.cogniclone.ai`      |
| Staging     | `https://api.staging.cogniclone.ai` | `https://staging.cogniclone.ai` |
| Local       | `http://localhost:8000`           | `http://localhost:3000`          |

## Conventions

- JSON requests send `Content-Type: application/json`.
- "Bearer" means `Authorization: Bearer <access_token>`.
- Every API request sends `X-Recorder-Version: <app version>` and
  `User-Agent: CogniClone-Recorder/<app version>` (`src-tauri/src/network/client.rs`), and nothing
  else that identifies the machine or the user. The updater's requests are not API requests.
- HTTP 426 from any endpoint means the recorder is too old; the client shows "Bitte aktualisiere den
  Recorder auf die neueste Version." where that call's error is shown, and does not retry.
- Refusals the server authors carry `{"error": <code>, "message": <German text>}`; the client shows
  `message` when present.

## API endpoints

### `POST /auth/signin`

Source: `src-tauri/src/network/auth.rs:83` (`sign_in`). Auth: none.

- Request: `{"email": string, "password": string}`.
- Response fields read: `access_token`, `refresh_token`, `email`, `message`, `error` (all optional).
- Status codes: none branched on. A body without `access_token` is a failed sign-in; the client
  shows `message`, else `error`, else a generic text.

### `POST /auth/desktop/exchange`

Source: `src-tauri/src/network/auth.rs:285` (`complete_within`) and `auth.rs:357`
(`probe_exchange_within`). Auth: none.

- Request: `{"code": string, "code_verifier": string}`. `code` comes from the browser callback; the
  verifier is the PKCE verifier whose S256 challenge went to `/desktop/authorize`. Neither the
  challenge nor the `state` is sent.
- Response fields read: same as `/auth/signin`.
- Status codes: 404 or 405, or a body that is not JSON of that shape, means the server lacks browser
  sign-in. Any other answer counts as supported; no `access_token` is a failed sign-in.
- Probe: before opening the browser the client posts the body `{}` (5 s timeout) and applies the same
  rule. The release workflow's `server-contract` job uses it too.
- Timeout for the real exchange: 15 s.

### `POST /auth/refresh`

Source: `src-tauri/src/network/auth.rs:408` (`refresh_session`). Auth: none.

- Request: `{"refresh_token": string}`.
- Response fields read: `access_token`, `refresh_token`, `email` (all optional). A new
  `refresh_token` replaces the stored one.
- Status codes: 400, 401, 403 mean the token is rejected and the user is signed out. Any other
  non-2xx is a transient error. A 2xx without `access_token` also signs the user out.

### `POST /generate`

Source: `src-tauri/src/network/upload.rs:52` (`upload_multipart`). Auth: bearer.
`multipart/form-data`, 300 s timeout.

Parts:

- `audio`: file `recording.wav`, `audio/wav`.
- `step_NN` (two digits, one per screenshot, `NN` is the step order): `image/png`, file name
  `step_NN.png`, built from the step number. `NN` may skip numbers (a failed capture, or a step deleted on the review screen);
  the parts are paired with `metadata.steps` in ascending `NN`.
- `metadata`: JSON text with
  - `guide_title`: string
  - `step_count`: number of screenshots
  - `pipeline_version`: integer
  - `generation_model`: string
  - `steps` (optional, only when there is one entry per screenshot): array of
    `{order, timestamp_seconds, click_x, click_y, trigger, marker_box?, capture_scope, password_check,
    window_list_partial?}`;
    `click_x`/`click_y` may be null, `marker_box` is `{x0, y0, x1, y1}` and is left out when absent,
    `capture_scope` is `window`, `monitor`, `monitor_fallback` or `unknown`, `password_check` is
    `ok`, `flagged`, `off` or `unknown`, `window_list_partial` is `true` when the step's window list
    was partial and left out otherwise (`src-tauri/src/output/step_meta.rs`).
  - `capture_scopes`: object counting the recording's screenshots per capture scope, every key
    present, `{window, monitor, monitor_fallback, unknown}`; steps without a record count as `unknown`.
  - `password_checks`: object counting them per password check outcome, every key present,
    `{ok, flagged, off, unknown}` (`src-tauri/src/network/upload.rs`).
  - `partial_window_lists`: integer, how many of the recording's screenshots came from a partial
    window list (with password masking on or off); counted apart from `password_checks`.
  - `pipeline_id` (optional, left out when nothing is selected): an id from `GET /pipelines`.
- `skip_pii_check` (optional): the text `true`, sent only when the check is skipped.

Headers (optional): `Prefer: respond-async` (RFC 7240) asks for asynchronous generation. The
recorder always sends it and handles both answers below.

`Idempotency-Key: <upload key>` (a UUID v4) names one send of a recording. The recorder sends the
same key on every attempt of a send, on the re-send after a 401, and on a later re-send of a
recording whose send got no `job_id`; a new send after the send's job completed or failed, or after
a redaction or step deletion changed what is sent, gets a new key. The server keeps a key, scoped to the user, for at least 24 h. A request with a key it already
holds for that user queues nothing new and answers `202` with the original `job_id` (and
`"status": "processing"`). A key it no longer holds is a new request, never a 4xx. A server
without this ignores the header.

Response:

- Without `Prefer: respond-async`: on 2xx the body is the SSE stream below.
- With `Prefer: respond-async`: once the recording is stored and the generation job is queued, the
  server answers `202` with `Preference-Applied: respond-async` and the JSON body
  `{"job_id": string, "status": "processing"}`. No stream is opened. The client fetches the guide
  later with `GET /generate/{job_id}/result`. A server that ignores the header answers with the SSE
  stream as above, so the client tells the two modes apart by the status code `202`.

Status codes: 401 refreshes the token and retries once, then signs the user out. Other 4xx except
429 are not retried. 429, 5xx, network errors and a `202` without a readable `job_id` are retried
with backoff (1, 2, 4 s), with the same `Idempotency-Key`.

### SSE events of `POST /generate`

Source: `src-tauri/src/network/sse.rs:88-149` (`consume_sse_stream`). Events are `event: <type>` and
`data: <json>` lines separated by a blank line. Unknown types are ignored.

| Event             | `data`                                                     | Client action |
|-------------------|------------------------------------------------------------|---------------|
| `status`          | `{"message": string}` or plain text; `{"type": "heartbeat", ...}` | Shows the message; heartbeats are skipped. |
| `job_id`          | `{"job_id": string}`                                       | Remembered, so a dropped stream can be resumed by polling `GET /generate/{job_id}/result`. |
| `result`          | `{"enriched": [object], "markdown": string, "job_id"?: string, "pdf_url"?: string}` | The final result. For a recording file, every link in `markdown` whose file name is `step_NN.png` (any directory or host) is rewritten to `bilder/step_NN.png` in the guide folder; other links stay. |
| `pii_blocked`     | `{"findings": any}`                                        | Passed to the UI; ends the stream. |
| `error`           | `{"message": string, "job_id"?: string}` or plain text     | Ends the stream with that message. |
| `resume_resubmit` | `{"job_id": string, "message": string}`                    | Passed to the UI. |

`markdown` starts with YAML front matter holding `title`; the client names the guide folder and the
recording from it (server: `sop_export_markdown.py:159`). Without a `title` the recording keeps its
name.

A stream that ends without `result` is an error.

A queued generation job (one that waits for a worker) keeps the stream open and sends `status`
messages such as `{"message": "Deine Aufnahme wird verarbeitet …"}` until work starts, then the
usual events through `result`. No queue position is sent, on the stream or anywhere else.

`pdf_url` is a path relative to the API base, `/guides/{guide_id}/export/guide.pdf`, served by
`GET /guides/{guide_id}/export/{file}` below. It needs the bearer token and does not expire, so the
same value works from a job result polled later. It is no longer a pre-signed storage URL.

### `GET /generate/{job_id}/result`

Source: `src-tauri/src/network/jobs.rs:35` (`poll_job_result`). Auth: bearer. 15 s timeout, polled
with backoff (3 s doubling, capped at 30 s).

- Response fields read: `status`, and
  - `completed`: `enriched`, `markdown`, `job_id`, `pdf_url` (same shape as the SSE `result`),
    plus `guide_id` (string), the saved guide, and `guide_name` (string, not read). An older job
    may lack both; the recorder then notifies without a link to the guide.
  - `processing`: keep polling. A queued generation job also answers `processing`; there is no
    separate status value for it.
  - `failed` or `partial`: `error` (string) is the message, German text meant for the user.
- Status codes: 401 refreshes the token and retries; other non-2xx are retried on the next attempt.

After a `202` the recorder polls this in the background, about an hour per job
(`src-tauri/src/commands/generate/handoff.rs`, `file_job.rs` for a recording file), and keeps the
job with the recording: in its recording file, or in `job.json` in a recording folder. At the next start it follows every job still `queued` or `processing` there again: a job
`GET /generate/incomplete` lists (or every one, when that list fails) for another hour, any other
with a single call (`src-tauri/src/commands/generate/catch_up.rs`). A job blocked by the PII check answers `failed` with its `error` text; the recorder keeps
that text in `job.json` and does not parse it.

The `completed` answer keeps `markdown` and `pdf_url`, so a client using asynchronous generation can
save both files locally after the fact.

### `GET /generate/incomplete`

Client: the catch-up on start (`src-tauri/src/network/jobs.rs`, `fetch_incomplete`; called by
`src-tauri/src/commands/generate/catch_up.rs`). Auth: bearer.

- Response: array of the caller's generation jobs that are queued or processing, each
  `{"job_id": string, "status": "processing", "guide_title": string, "created_at": string}`
  (`created_at` is an ISO 8601 timestamp). An empty array when there are none. Only the caller's
  own jobs are listed.
- Status codes: 401 refreshes the token and retries once; any other non-2xx is an error.

### Retries and retention of generation jobs

- The server retries an interrupted generation job itself, at most twice. `resume_resubmit` is
  sent only for a job whose stored recording is gone, so the client has to upload it again.
- The server keeps the uploaded recording, encrypted, only until the job ends (completed or
  finally failed). Anything older than 24 hours is deleted, whatever the job's state.

### `GET /guides/{guide_id}/export/{file}`

Fetched with the `pdf_url` of a `result` (`src-tauri/src/commands/generate.rs`, `download_pdf`).
Auth: bearer.

- `file` is `guide.pdf`, `guide.md` or `guide.json`; the optional query `revision_id` pins a
  revision, without it the guide's current revision is served.
- Response: the file's bytes with `Content-Type` `application/pdf`, `text/markdown; charset=utf-8`
  or `application/json`, and `Content-Disposition: attachment; filename="<file>"`.
- Status codes: 401 refreshes the token and retries once; 404 for a guide the account cannot see
  or a file that does not exist.

### `GET /pipelines`

Source: `src-tauri/src/network/pipelines.rs:29` (`fetch_pipelines`). Auth: bearer.

- Response: array of `{"id": string, "display_name": string, "description"?: string}`. An empty array
  means no selector. Only `id` is ever sent back (as `metadata.pipeline_id`).
- Status codes: any non-2xx is an error.

### `GET /quota`

Source: `src-tauri/src/network/quota.rs:46` (`fetch_quota`). Auth: bearer.

- Response fields read:
  - `count`, `limit`, `remaining`: integers
  - `features` (optional): `{"advanced_settings"?: bool}`
  - `generation_settings` (optional): `{"pipeline_versions"?: [int], "models"?: [string],
    "default_model"?: string}`. When absent the client assumes versions `[1, 2]` and model
    `azure/gpt-5.4`.
- Status codes: any non-2xx is an error.

### `GET /org/glossary`

Source: `src-tauri/src/network/glossary.rs:24` (`fetch_glossary`). Auth: bearer. Read by the
Wörterbuch page of the settings window; the recorder never adds or deletes terms.

- Response fields read: `terms`: array of `{"id": string, "term": string}`, in the order shown
  (the server sorts them case-insensitively by `term`; each also carries `created_at`, not read);
  `can_edit` (bool, absent means false): the caller may add and delete terms, in the web app.
- Status codes: 404 means the server does not offer the org glossary (a build without it); the page
  says so neutrally, so the `server-contract` release job does not check this endpoint. Any other
  non-2xx is an error.

### `POST /client-reports`

Source: `src-tauri/src/network/reports.rs:75` (`submit_report`). Auth: bearer. 15 s timeout.

- Request: `{schema_version, report_id, kind, occurred_at, app_version, os, os_version, arch, locale,
  phase, message, location, log_tail, settings, job_id, comment}`.
  - `schema_version`: `1`
  - `kind`: `panic`, `command_error` or `ui_error`
  - `phase`: `startup`, `login`, `idle`, `recording`, `review`, `processing`, `settings` or `unknown`
  - `log_tail`: array of strings
  - `location`, `job_id`, `comment`: string or null
  - `settings`: null or `{upload_target, pipeline_version, generation_model, hide_from_screenshots,
    skip_pii_check}`
- Response fields read: `report_id` (optional; the client falls back to its own number).
- Status codes: 401 refreshes the token and retries once; any other 2xx means handled, any other
  non-2xx is a failure and the report stays on disk.

## Web app pages

### `/desktop/authorize`

Source: `src-tauri/src/commands/auth.rs:231`; checked by the `server-contract` job in
`.github/workflows/release.yml` (it must not answer 404). The recorder opens it in the browser with
the query `redirect_uri`, `state`, `code_challenge`, `code_challenge_method=S256`. `redirect_uri` is
`http://127.0.0.1:<port>/callback`. The web app returns there with `code` and `state`, or with
`error` (`access_denied`, `server_error`).

### `/desktop/signed-in` and `/desktop/sign-in-failed`

Source: `src-tauri/src/network/loopback.rs:67-68`. The loopback listener answers the browser with a
302 to `/desktop/signed-in` on success, or to `/desktop/sign-in-failed?reason=<reason>` with
`reason` one of `verification`, `denied`, `unsupported`, `error`.

### `/chat?guideId=<guide_id>`

Source: `src-tauri/src/commands/generate/notify.rs`. Opens a guide in the web app. On Windows the
recorder's "Anleitung fertig" notification opens it in the browser on a click, with the web app
base of the Upload target (the table under Base URLs; a runtime config `webapp_url` overrides it)
and the `guide_id` of the completed `/result`.

### `/account?tab=woerterbuch`

Source: `src/components/settings/GlossaryPage.tsx` (`GLOSSARY_EDIT_PATH`). The web app's Wörterbuch
tab, where terms are added and deleted. The Wörterbuch page links there when `GET /org/glossary`
says `can_edit`, with the web app base of the Upload target, as for `/chat` above.

## Changing the contract

1. The change lands in this file first.
2. Then in the server, deployed to production.
3. Then in the recorder.

The `server-contract` job (`.github/workflows/release.yml:17`) holds the release tag until
production serves what the build needs; a new endpoint the app depends on gets a line there.
Whether a change may break older clients is set by the contract phase line in `AGENTS.md`.

Under way: queued and asynchronous generation. The recorder hands off with `Prefer: respond-async`
(#147); at the next start, `GET /generate/incomplete` tells which jobs the app still has to follow
(#151).
