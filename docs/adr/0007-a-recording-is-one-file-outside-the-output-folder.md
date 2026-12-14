# A recording is one SQLite file in the data folder; the output folder holds only guides

Until now a recording was a folder in the output folder. Its `screenshots/` subfolder held
`step_NN.png`, `step_NN.json` and `redactions.json`; next to it lay the narration WAV, and
`pending.json`, `unrecorded.json` and `job.json` held its state. `guide.md` and `guide.pdf` were
written into the same folder.

Now a recording is one SQLite file, `recordings/<id>.sqlite` in the data folder (Tauri's
`app_local_data_dir()`, so it never roams with a Windows profile). The user cannot move it. It
holds the steps with their metadata and screenshots, the narration, the redactions, the
unrecorded windows, the handed-off job and the recording's state. The output folder gets only
what Generate makes. The recordings screen replaces "Aus Ordner generieren".

1. **One file per recording, with screenshots and narration inside it.**
   - The file runs in rollback-journal mode (`journal_mode=DELETE`) with `synchronous=FULL`,
     `secure_delete=ON` and a 64 KB page size.
   - Each step is written in one transaction. One writer thread per recording owns the
     connection; capture threads, the audio callback and the unrecorded-window watch send to it
     over a channel.
   - The narration is stored in chunks of about one second, each with its sample offset, and
     assembled into a WAV at upload.
   - The schema version lives in `PRAGMA user_version`. An app migrates an older file forward in
     one transaction, and refuses a newer file, telling the user to update.
2. **The output folder holds only guides.**
   - Each guide gets its own folder, `YYYY-MM-DD HH-MM <title>/`, named from the recording's Start,
     with `guide.md`, `guide.pdf` and `bilder/`.
   - `bilder/` holds the screenshots with the recording's redactions burned in. The recorder
     rewrites the image links in the server's `guide.md` to point there.
   - If the name is taken, " (2)" is added. The recording stores which folder is its own.
   - Generating again clears that folder and writes it anew. If the user moved or renamed it, a new
     one is made.
3. **Retention.**
   - A recording counts as generated once the server has finished its job, even if saving the
     guide locally failed.
   - A generated recording stays until the user deletes it.
   - Any other recording is unfinished and is deleted 30 days after Stop. A recording that never
     reached Stop, because the app crashed, counts from its last step, or from Start if it has no
     step.
   - A file that cannot be read is deleted 30 days after its modification time only when it is
     corrupt: not a SQLite database at all, or one SQLite finds damaged. A lock, an I/O or
     permission error, or a failed migration keeps the file, and the next check tries again.
     Automatic deletion fails safe: a passing error never costs a generated recording. The user
     can still delete any such file by hand.
   - The check skips a file from a newer app, the recording being recorded, the one open for
     review and one whose job runs; a recording whose job cannot be read at that moment stays
     for the next check. The check runs at start and every 6 hours and reads the system clock, so a
     recording goes at the first check after its 30 days, and a clock set far ahead deletes early.
   - Recording deletion ("Löschen" on the recordings screen, "Verwerfen" for an unfinished
     recording) deletes the file for good. It is confirmed in a dialog that says the guide in the
     output folder and on the server stays, and that the guide can no longer be made again from the
     original data.
   - A recording whose job is running cannot be reviewed, edited or deleted, by the user or by the
     30 days.
4. **Old recording folders stay where they are.**
   - They are not imported, moved or deleted. The recordings screen shows only recordings in the
     new format.
   - The code that follows a handed-off job through `job.json` in a folder stays for one release,
     so a job started before the update is still saved. It is removed in the release after that.

## Why

- **A crash leaves no half step.** A writer was hard-killed 40 times at random moments, with
  screenshots of 900 KB (the average size in real recordings).
  - A folder of plainly written files, as `step_NN.png` is written today, was left with a
    truncated PNG or a PNG without its JSON in 30 runs. The SQLite file was left like that in none,
    and its `integrity_check` passed every time.
  - Writing a step took about 6 ms (median) in rollback-journal mode, 2.5 ms with WAL and 2.7 ms as
    loose files. Capturing a step takes far longer than any of these. Reading all 30 steps took
    101 ms against 41 ms, which the upload dwarfs.
  - At the default 4 KB page size, single writes spiked to 64 ms, hence 64 KB.
  - The test killed the process; it did not cut the power.
- **A recording is one unit.** A step, a step deletion, a box and the state change together or
  not at all. Deleting, copying or backing up a recording is one file operation, and nothing needs
  a second format for a backup.
- **The user's folder shows only finished work**, and the local `guide.md` no longer shows
  screenshots without their redactions.

## Considered and rejected

- **Keep the folder, move it to the data folder, and write each file atomically** (temp file and
  rename, the step's JSON last as its commit mark, as `job.json` and `redactions.json` are already
  written). This fixes torn files but not the unit: a step, its deletion, the boxes and the
  pending state stay separate files that a crash can leave out of step. Deleting the recording is
  still a walk over a folder.
- **One database for all recordings, with screenshots as loose files beside it.** Deleting a
  recording becomes a database row plus files that can drift apart. A backup, or a copy to another
  machine, needs its own export format.
- **Screenshots outside the file, only metadata inside.** The same drift, for a speed gain the
  measurement does not show at these sizes.
- **A zip or other archive per recording.** Also one file, but with no transactions: every change
  rewrites or appends to the archive, and a crash mid-write corrupts it.
- **WAL mode.** It is faster per write, but an open recording is then three files (`.sqlite`,
  `-wal`, `-shm`), and copying one while the app runs can miss the newest steps. One writer per
  recording gains nothing from WAL's concurrent readers.
- **The narration as a WAV file beside the `.sqlite`, or written into it once at Stop.** Simpler,
  but a crash loses the narration (today the WAV is finalized only at Stop), and the recording is no longer
  one file.
- **The roaming `app_data_dir()`.** On a domain with roaming profiles, gigabytes of recordings
  would sync at every logon and logoff.
- **Delete the recording right after Generate, or after a fixed time.** The owner wants generating
  again to stay possible. The recordings screen makes the space it takes visible and deletable
  instead.
- **Encrypting the file.** The data folder belongs to the user's account already, so the gain is
  small for a new dependency (SQLCipher). It can be added later.

## Consequences

- With `secure_delete`, a deleted step or a replaced box is overwritten in the file and does not
  linger in free pages. The rollback journal holds old pages only while a transaction runs.
- The data folder grows without limit for generated recordings. Settings show how many recordings
  it holds and their total size, with a link to the recordings screen.
- An unfinished recording from before the update is no longer offered and cannot be generated.
  Its files stay in the output folder, and the changelog says so.
- The folder picker, the code that reads a folder, and the frontend's path-based screenshot and
  review commands go away. Screens address a recording and its steps by id. The folder-based tests
  are rewritten with them.
- What leaves the machine is built from the file instead of the folder: `network/upload.rs`,
  `commands/generate/redact.rs`, `output/redactions.rs` and `capture/unrecorded.rs`, all door
  paths. The redaction refusal of ADR 0003 for an unreadable boxes file now means an unreadable row.
- The wire format of the server contract does not change. The parts keep their names, and
  `step_NN` gets a file name built from the step number. Two sentences in
  `docs/server-contract.md` (the screenshot file name "from the local screenshot", and `job.json`
  in the recording's folder) are reworded in the change that builds this.
- The error-report scrubber learns the guide folder name, which has a space before the title, and
  the data folder with its recording ids. Today it replaces only up to the first space, so the
  title would leak.
- Guide folder names are cleaned for Windows: characters not allowed in names, a trailing dot or
  space, reserved names, and a length that keeps `bilder/step_NN.png` under 260 characters.
- Generating again overwrites edits the user made in `guide.md`.
- A recording without a microphone stores no narration chunks. The upload sends one second of
  silence, as `write_silent_wav` does today: nothing more leaves the machine than for a folder
  recording without a microphone.
- Assembling the WAV from chunks is one more full copy in memory at upload, on top of the in-memory
  request that is already a known gap. Streaming the upload stays a separate change.
- ADR 0003 is partly superseded. The stored screenshots stay the originals, and boxes are still
  burned in only for what leaves the machine. But `bilder/` is now a redacted copy on disk, the one
  ADR 0003 rejected. It is written per Generate and never kept in sync, and the originals are no
  longer anywhere another tool reads.
- ADR 0004 is partly superseded. Step numbers stay labels that never change, but they are stored
  in a column, not taken from the file name.
- The start-up question about an unfinished recording becomes a hint on the start screen that
  leads to it, shown as long as the recording exists.
