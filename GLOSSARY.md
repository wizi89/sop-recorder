# CogniClone Recorder

The desktop app that records a workflow on the user's machine, with narration and one screenshot per
action, and sends it to the server, which turns it into a guide. German UI words are given in
quotes where the UI uses them.

`_Avoid_:` lists specific synonyms that must not be used for the term in code or docs; generic
words are not listed. `scripts/check_glossary_terms.py` checks every entry without a qualifier in
parentheses.

## Language

### Recording

**Recorder**:
The desktop app this repo builds. It records and sends; it does not write guides itself.
_Avoid_: client app, capture tool

**Server**:
The service that turns a recording into a guide. The recorder knows it only through the server
contract.

**Recording**:
One run from Start to Stop: the narration and the steps captured in it, kept together as one file in
the data folder, out of the user's sight. Only its guide is written where the user looks.
_Avoid_: recording session, capture (for the whole run)

**Narration**:
What the user says while recording, kept as one audio track for the whole recording. It is never cut
per step.
_Avoid_: voice-over

**Step**:
One user action during a recording, a left click or the Return key, documented by one screenshot.
_Avoid_: click (for the step itself)

**Step number**:
The label a step gets when it is captured. It never changes: numbers can have gaps, and their order
is the order of the steps.

**Trigger**:
What started a step: a click or the Return key.

**Failed capture**:
A step whose screenshot could not be taken or saved. It leaves a gap in the step numbers and is
reported before Generate.

**Marker**:
The ring drawn around the click point on a step's screenshot. The clicked spot itself stays
unchanged.

**Recording bar**:
The small always-on-top window shown while recording. It is not part of any screenshot.

**Unfinished recording**:
A recording the server has not finished a guide for yet. The start screen offers to pick it up
again. It is deleted 30 days after Stop, or after its last step (Start if it has none) if the app
closed before Stop. A broken file goes 30 days after its modification time only when it is
corrupt (not a SQLite database, or a damaged one), generated or not; any other broken file
stays. The start-screen hint shows only the unfinished recordings that need the user (not sent, failed); a
running one shows only on the Aufnahmen page.

### Capture

**Monitor**:
One physical display. A step only ever shows the monitor its click landed on.

**Capture mode**:
The user's choice of what screenshots show: the active window ("Aktives Fenster") or the whole
monitor ("Ganzer Bildschirm"). It is fixed for a recording when it starts.

**Active window**:
The window the user is working in at a step, together with the window that owns it and the menus or
dropdowns it has open. The default capture mode shows only this.
_Avoid_: focused window

**Capture area**:
The part of the monitor a step's screenshot keeps.

**Capture scope**:
What a step's screenshot actually shows: the active window, the monitor by choice, the monitor
because no usable window was found (monitor fallback), or unknown.

**Unrecorded window**:
A window in which the recorder cannot see clicks or the Return key, because its app runs with more
rights than the recorder (an app run as administrator, an installer, the Windows security prompt).
Steps there are not recorded; the user is told so.
_Avoid_: administrator window, elevated window (in user-facing text)

**Limbo**:
The time between two steps in which the user worked in one or more unrecorded windows. It names
the apps, takes no step number and leaves no gap in the step numbers. The review screen shows it as
"Nicht aufgenommen".
_Avoid_: gap (for this), stretch

### Privacy

**Masking**:
The recorder blacking out, automatically and before anything is saved, what must not appear in a
screenshot: password fields, and other apps' windows lying over the capture area.
_Avoid_: redaction (for the automatic part)

**Password check**:
The search for password fields in the windows a step shows. Its outcome per step is ok, flagged, off
or unknown.

**Flagged**:
A password check outcome: the check could not confirm it found every password field.
_Avoid_: failed (for this outcome)

**Partial window list**:
A step for which the recorder could not see every window over the capture area, so another app's
window may not have been masked.

**Review mark**:
The "Prüfen" mark on a step the user has to look at before Generate: its password check is flagged
or unknown, its capture scope is a fallback or unknown, its window list was partial, or it has no
capture record. A check that is off does not mark the step. One tick confirms all
marked steps of a recording.
_Avoid_: flag (for the mark)

**Redaction**:
A box the user draws on a step on the review screen. It is blacked out in what is sent and in the
guide folder's images; the screenshot in the recording stays the original.
_Avoid_: blur, mask (for a user's box)

**Step deletion**:
Removing a step on the review screen. Its number stays a gap, and its narration is still sent.

**PII check**:
The server's check of a recording for personal data before it generates. It can refuse a recording,
and the user can switch it off.
_Avoid_: privacy check, PII filter

**Error report**:
A description of a failure, with a cleaned-up log excerpt, sent only with the user's consent.
_Avoid_: crash report

### Generation

**Review screen**:
The screen between Stop and Generate where the user looks over, redacts and deletes steps.

**Generate**:
Sending a recording to the server and receiving its guide back. It can be repeated from the
recordings screen while the recording exists.

**Guide**:
The step-by-step instructions the server makes from one recording, saved in its own folder in the
output folder, with its images. Generating again overwrites that folder.
_Avoid_: SOP (for the file)

**Data folder**:
The recorder's own folder on the user's machine, where recordings are kept. The user does not
choose or open it.

**Output folder**:
The one place the user chooses ("Ausgabeordner"). Only guides are written there, never a recording.
_Avoid_: export folder

**Guide folder**:
The folder one guide gets in the output folder, named from the recording's date, time and title. It
holds the guide as Markdown and PDF and its images in `bilder/`.

**Recordings screen**:
The screen that lists every recording still on the machine, with its size and state, and lets the
user generate it again or delete it.
_Avoid_: recordings list

**List state**:
Where a recording stands on the recordings screen, from its latest generation job. *Processing*:
that job is queued or running. *Failed*: that job failed, even when an earlier one made a guide.
*Done*: a guide was made and the latest job neither runs nor failed. *Not sent*: no job, and no
guide yet. Two flags stand in for the rest: *too new* (a file from a newer recorder) and *broken*
(a file that cannot be read); such an entry shows only its size, and can only be deleted. Not the
same as an unfinished recording, which also covers processing and failed recordings without a guide.

**Recording deletion**:
Removing a recording's data from the machine for good ("Löschen", and "Verwerfen" for an unfinished
recording). Its guide in the output folder and on the server stays.

**Generation job**:
The server's run that turns one recording into a guide. The recorder can follow it again after its
connection drops. A generation job runs while it is queued or processing, the server has
not finished it, and it was handed off within the last week (at most an hour ahead of the clock).

**Upload key**:
The random id of one send of a recording, kept in the recording file from before the first
request until the send's generation job completes or fails or what is sent changes (a redaction, a
deleted step), and sent with every attempt and re-send as the `Idempotency-Key` header. A server
that dedupes answers a repeat with the generation job it already queued instead of queuing a second.

**Pipeline**:
A named way of generating a guide that the server offers and the user can pick.

**Generation model**:
The AI model the server uses to write the guide, chosen from the ones the server offers.

**Quota**:
How many guides the user may generate, and how many are left.

**Org glossary**:
The names and terms an org keeps so the server spells them right in narration and guide
("Wörterbuch"). Every member sees it in the recorder; it is changed only in the web app.

**Upload target**:
Which server a recording goes to: production, staging or local.

### Account

**Desktop sign-in**:
Signing in through the user's browser, which gives the recorder a session of its own, separate from
the browser's.
_Avoid_: desktop login, device login

**Password sign-in**:
Signing in with email and password in the app itself; the second way in, kept for machines where the
browser handoff fails.
_Avoid_: legacy login

**Session**:
The recorder's signed-in state, which survives a restart until the user signs out or the server
rejects it. Never a recording.

**Server contract**:
The agreed wire format between recorder and server, written in `docs/server-contract.md`. Both
sides follow it.
_Avoid_: API spec
