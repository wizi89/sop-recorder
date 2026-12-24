# SOP Recorder

Desktop app that captures screen clicks and audio narration, then generates polished SOP (Standard Operating Procedure) documents using AI.

Built with [Tauri v2](https://tauri.app/) (Rust + React + TypeScript).

## Download

Download the latest installer from [GitHub Releases](https://github.com/wizi89/sop-recorder/releases/latest). On Windows, run the `.exe` -- no dependencies required, no admin rights needed. On macOS, download the `.dmg`, open it, and drag the app into Applications.

### First run on macOS

The macOS app is signed with cogniclone's Apple Developer ID and notarized by
Apple, so it opens by double-clicking like any other program.

**Three permissions are needed, and the app asks for them on first run.** The
microphone is granted in a dialog; Screen Recording and Accessibility are
switches in System Settings, and the app links straight to each pane. Screen
Recording is the one permission macOS reports only to a freshly started
process, so the app keeps showing it as missing until you use **App neu
starten** -- the button is on the permission screen for exactly this.

**Permissions survive updates.** macOS ties them to the certificate that signed
the app, and every release is signed with the same one. If CogniClone is ever
missing from the Screen Recording list, add it by hand with **+** at the bottom
of that list.

### Signing in

**Mit Browser anmelden** opens your web browser, where your password manager can fill in
the form -- or, if you are already signed in on the website, you only confirm.
The app never sees your password. If the browser cannot reach the app -- for
example because security software blocks it -- the form behind
**Ohne Browser anmelden** signs you in inside the app, and the failed browser
attempt becomes an error report, so we learn about it.

## How it works

1. Click **Aufnahme starten** (Start Recording)
2. Perform your workflow -- every mouse click is captured as a screenshot
3. Narrate what you're doing -- audio is recorded simultaneously
4. Click **Aufnahme stoppen** (Stop Recording)
5. Review, then **Generate**: the app uploads screenshots + audio to the server, which transcribes and writes a step-by-step guide with Azure AI services in Germany West Central
6. The guide is saved locally as markdown, with the PDF the server rendered

What leaves your computer, and when, is listed in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md#what-leaves-the-machine).

## Privacy

The full text, in German, is [docs/PRIVACY.md](docs/PRIVACY.md). In short:

- **Windows:** a screenshot shows only the window clicked in, with its dialogs and menus (setting "Aktives Fenster", the default). With "Ganzer Bildschirm" it shows the whole monitor.
- **Blacked out before saving (Windows):** password fields, when "Passwortfelder schwärzen" is on (the default). In "Aktives Fenster", other apps' windows over the captured one are blacked out too, such as notifications and always-on-top windows.
- **macOS:** the whole monitor, nothing blacked out automatically.
- **Marked "Prüfen":** a step the password check could not confirm, or one that fell back to the whole monitor; every step of a recording made with an earlier version. Generating needs a tick that the marked steps were checked.
- **Review screen:** you can black out areas with a frame, or delete a step. Frames are burned into the uploaded copy only, and the files on disk stay unchanged. Deleting a step does not cut the audio: its narration is still sent. Deleting a step does not black out what that step opened in the next step's screenshot; black it out there.
- **Sent at Generate:**
  - the screenshots as described above,
  - the whole audio,
  - per-step metadata.
- **Not sent:** typed text.
- **Kept on the server:** screenshots, transcripts and guides, "bis Sie die Anleitung löschen" (until you delete the guide). Their content is stored encrypted, with a few exceptions such as search values and short names made from titles. The audio is deleted from the server once processing ends, also when it fails. Backup copies are deleted later. The content of AI calls is not stored unless your company switches that on.
- **Not checked on the client:**
  - anything else visible in the window, such as names, e-mail addresses and text in ordinary fields,
  - a password made visible with "show password", since it is no longer a password field,
  - other apps' windows with "Ganzer Bildschirm" (only password fields are blacked out there),
  - anything on macOS,
  - what a deleted step opened, as it shows in the next step's screenshot,
  - the audio.

  Before the AI writes the guide, the server searches the transcript and the screen text for e-mail addresses, IBANs, IP addresses, German tax IDs, and credit card, German social security and German ID card numbers, and stops when it finds one. It does not find all of them: IP addresses and the tax, social security and ID card numbers count only with a matching word before them. It does not detect names, postal addresses, passwords or confidential content, and finds phone numbers only rarely. Text recognition and transcription run before this search. That check can be switched off.

## Features

- Screen capture on mouse click with click position overlay
- Audio recording (16kHz mono WAV, resampled from the device's native rate through an anti-aliasing filter)
- Single running instance: launching the app again brings the running one to the front
- Server-side AI pipeline with SSE progress streaming
- Local copy of each guide in its own folder: markdown, the server-rendered PDF and its images
- Sign-in through the user's browser (loopback redirect with PKCE), session in the OS keyring
- Recordings kept by the app (one file each, unfinished ones deleted after 30 days); the Aufnahmen page reopens, sends again or deletes them
- Auto-updater via GitHub Releases, with an opt-in beta channel
- German UI (i18n)
- Per-user NSIS installer on Windows (no admin rights)
- macOS `.dmg` and `.app` bundles

## Development

### Prerequisites

- [Node.js](https://nodejs.org/) 24 (pinned in `.nvmrc`)
- [Rust](https://rustup.rs/) stable
- Windows 10/11 for Windows installers
- macOS 14+ with Xcode Command Line Tools for macOS bundles

### Setup

```bash
npm install
```

### Run in dev mode

```bash
npm run app             # whatever backend Settings says
npm run app:staging     # against staging, without touching Settings
npm run app:local       # against a server on localhost:8000
npm run app:production
```

The dev build shares its single-instance lock with the installed app. While an installed CogniClone is running, the dev build brings that one to the front and quits -- quit the installed app first.

#### Choosing a backend without opening Settings

`--local`, `--staging` and `--production` point the app at that backend for one
run. They override `upload_target` and leave it alone, so a run started with
`--staging` does not change what the app does the next time it is opened
normally. Giving two different backends at once is refused rather than resolved,
because recording against production while believing you are on staging is the
confusion these flags exist to remove.

The app says which backend it is on, on the terminal and in the log:

```
cogniclone: backend overridden on the command line: --staging (https://api.staging.cogniclone.ai)
```

A packaged build takes the same flags -- useful for testing the real `.app`
against staging, which is not something Settings can express:

```bash
/Applications/cogniclone.app/Contents/MacOS/cogniclone --staging
```

This is a convenience spelling of the `COGNICLONE_API_URL` and
`COGNICLONE_WEBAPP_URL` variables that already existed, so it grants nothing new
-- which is why it is not restricted to debug builds. Precedence, highest first:
the flag, those variables, `config.toml`, then the compile-time default. See
`src-tauri/src/runtime_config.rs`.

#### macOS: stop the Keychain asking for your password on every rebuild

The recorder keeps your login in the macOS Keychain. The Keychain grants access
to a *code identity*, and a dev build is ad-hoc signed -- so that identity is
just the binary's hash, which changes on every `cargo build`. Each rebuild looks
like a new program that was never granted access, and macOS asks for your
password again. "Always Allow" only whitelists the one build it was clicked for.

Signing every dev build with one stable certificate fixes it:

```bash
./scripts/macos-dev-cert.sh   # once per machine
```

This creates a self-signed "CogniClone Dev" code-signing identity in your login
keychain. `src-tauri/.cargo/config.toml` then routes `cargo run` and `cargo test`
through `scripts/macos-dev-sign-run.sh`, which signs the binary with it before
running. The next keychain prompt is the last one -- click "Always Allow".

The setup is local-only and fail-safe: without the identity the runner execs the
binary unsigned, exactly as cargo would, so CI and fresh clones are unaffected.
It does nothing for shipped builds, which need a real Developer ID certificate
and notarization (see below).

### Run tests

```bash
npm test                          # Frontend tests (vitest)
cd src-tauri && cargo test --lib  # Rust tests
npm run e2e:build && npm run e2e  # The real app, driven through its window (Windows)
```

The end-to-end run starts the debug build against fake servers, so it never touches your installed app's login or settings. It does open a tab in your default browser per sign-in, which the test then takes over.

### Build installers

```bash
npm run build:desktop
```

The default Tauri build creates the platform bundle targets configured for the current OS. Windows uses `src-tauri/tauri.conf.json`; macOS additionally merges `src-tauri/tauri.macos.conf.json`.

For platform-specific builds:

```bash
npm run build:windows  # Windows NSIS installer
npm run build:mac      # macOS universal .app + .dmg, run this on macOS
```

The Windows NSIS installer is created in `src-tauri/target/release/bundle/nsis/`. The macOS universal `.dmg` and `.app` bundles are created in `src-tauri/target/universal-apple-darwin/release/bundle/`.

From a Windows machine, the fastest validation loop for macOS packaging changes is to run `npm test`, `npx tsc --noEmit`, and use the CI workflow on the feature branch so the macOS GitHub Actions runner builds the `.dmg`. Native macOS bundling must run on macOS.

## Project structure

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): modules, the life of a recording, what is sent where, and known gaps.

## CI/CD

- **CI** (`ci.yml`): Runs on push to `main`, `feature/**`, pull requests, and manual dispatch. Tests, `cargo fmt --check`, clippy with `-D warnings` and the TypeScript check run on every change that touches code, on both Windows and macOS; the installers do not, because a macOS bundle takes about ten minutes and most commits cannot affect packaging. Installers are built on `main`, on a manual run (`gh workflow run ci.yml --ref <branch>`), or when a commit pushed to `main` or a `feature/**` branch has `[build]` in its message -- pull-request runs and other branches ignore the marker -- and are uploaded as artifacts. An `e2e` job drives the real app through its window on Windows only: WKWebView on macOS offers no port for Playwright to attach to, so macOS-specific behaviour is checked by hand. A first `changes` job skips the tests, `e2e` and the installers when a push or pull request touches only `*.md` files and `docs/` (a manual run always counts as code), and a final `ci` job, required by branch protection together with the One-way Door marker, passes when every other job succeeded or was skipped and fails otherwise. CI runs on pull requests into any base, integration branches too, and its `required-checks` job (`scripts/check_required_checks.py`) fails when a pull-request job is neither a required check nor behind one; a job that checks nothing is exempted by a `# required-checks: exempt -- <reason>` comment above its key
- **Release** (`release.yml`): Runs on `v*` tags -- Windows/macOS release builds + GitHub Release with auto-updater manifest. A `server-contract` job runs first and refuses the release while production does not serve an endpoint the build depends on, so the server is always deployed before a recorder that needs it

## License

BSL-1.1
