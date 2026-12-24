# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- The review screen now says what stays on the server: the audio is deleted after processing, while screenshots and transcript are kept encrypted until you delete the guide.
- The question before switching off the personal data check now names what the check searches for, and says that it does not detect names, postal addresses, passwords or confidential content, and phone numbers only rarely. It also says that the setting applies to this PC, not to your account.

### Fixed

- When the server is busy, sending a recording no longer fails at once: the app waits and tries again. When your sign-in has run out during the send, the app renews it once and sends again before it asks you to sign in.

## [0.22.0] - 2026-12-14

### Added

- Einstellungen has a new "Wörterbuch" page: the names and terms of your organisation that CogniClone spells right in your guides. If you may change the list, a link takes you to the web app, where terms are added.
- Einstellungen has a new first page, "Aufnahmen": every recording the app keeps on this PC, newest first, with its date and time, size and state ("unfertig", "in Bearbeitung", "fehlgeschlagen", "fertig"), and how many recordings there are and how much space they take. Recordings sent for processing that are still running or failed are shown on top; a failed one shows the server's message and "Erneut senden". From the list you open a recording on the review screen (it replaces the one shown there, whose changes are already saved), open its guide folder, or delete it ("Löschen", or "Verwerfen" for an unfinished one) after a question that says the guide in the output folder and on the server stays, and that the guide can no longer be made again from the recording. The recording open on the review screen can be deleted too; the main window then returns to the start screen. Only a running recording, or a recording being sent, refuses this. The page updates every few seconds while it is open.
- While a recording is unfinished or its guide could not be made, the start screen shows a hint with "Anzeigen", which opens the "Aufnahmen" page. A guide that failed while the app was closed shows there at the first start.
- On Windows, a notification says "Anleitung fertig: <Titel>" when a guide made in the background is ready; a click opens it in the web app, also from the notification center and after the recorder has closed. If the server could not make the guide, the notification "Anleitung fehlgeschlagen: <Titel>" shows the server's reason. This also works for a guide that finishes after the app was restarted.

### Changed

- Closing the main window no longer quits CogniClone: it keeps running in the background, with its icon in the notification area (Windows) or the menu bar (macOS). A click on the icon, or "CogniClone öffnen" in its menu, shows the app again (the recording bar during a recording); "Beenden" in the menu quits, and first stops a running recording (or lets a Stop already under way finish) so it stays as an unfinished recording with all its steps. On Windows, the first time you close the window, a notification says "CogniClone läuft im Hintergrund weiter. Beenden über das Symbol im Infobereich."
- The recorder has the CogniClone look of the website and the web app: the brand's colours, fonts and logo. It stays dark; Einstellungen has a new "Dunkler Modus" switch for a light look, which every recorder window follows at once.
- After "Generieren" you no longer wait for the guide: the app says "Deine Aufnahme wird verarbeitet. Du kannst weiterarbeiten." and you can start the next recording at once. When the guide is ready, it is saved into its guide folder, even while you record. If the server could not make the guide, the "Aufnahmen" page shows the recording with "Erneut senden"; a recording that is still being processed or is done cannot be sent again by mistake.
- A guide that was still being made when you closed the app is no longer lost: at the next start (once you are signed in) the app checks on it, and saves it into its guide folder as soon as it is ready. If the server could not make it, the "Aufnahmen" page offers to send it once more.
- Recordings are kept by the app itself and no longer in the output folder. The output folder now holds only guides.
- Each guide gets its own folder in the output folder, named after the recording's date, time and title, with `guide.md`, `guide.pdf` and its images in `bilder/` (with your black boxes burned in).
- A recording left unfinished by an earlier version is no longer offered at start and can no longer be made into a guide; its files stay in the output folder, untouched. A guide that was already being made when you updated is still saved into that recording's folder.
- Generating a guide again overwrites the changes you made in its `guide.md`.
- "Abbrechen" on the recording bar now deletes the recording for good, as the bar says; before, it stayed on the PC.
- The start screen no longer asks about an unfinished recording when the app starts; its hint leads to the "Aufnahmen" page instead.
- The review screen says before you generate that the recording is sent encrypted and that the uploaded copy is deleted from the server once processing ends. The finished guide and its screenshots stay on the server as before, until you delete the guide.
- Einstellungen is one larger window with a sidebar and four pages: "Aufnahme" (Aufnahmebereich, Passwortfelder schwärzen, In Screenshots ausblenden), "Datenschutz" (PII-Prüfung, Fehlerberichte), "Allgemein" (Anleitungsverzeichnis, Dunkler Modus, Beta-Versionen, Protokollverzeichnis) and, where these settings were shown before, "Erweitert". "Speichern" saves the changes from every page at once. The sidebar works with the arrow keys too.
- The title bars of the recorder windows follow the light or dark look.
- The review screen now says "(eventuell auch der Klick danach)" after the names of programs that could not be recorded: the step after such a program may be missing, but when you leave it with Alt+Tab, that step is recorded.
- A recording that is open on the review screen, or being sent from it, can no longer be deleted from another window; "Verwerfen" on the review screen still deletes it.
- "Aus Ordner generieren" is gone: to make a guide again, use "Erneut senden" or open the recording on the "Aufnahmen" page.
- The review screen has a new "Später" button: it returns to the start screen without sending or deleting the recording. The recording stays "unfertig" on the "Aufnahmen" page and in the start-screen hint, so you can open it again later.

### Fixed

- A guide's folder is named after the guide's own title, for example "2026-12-14 17-25 Zwischen Desktop und Downloads im Explorer", instead of "SOP" and the date and time a second time. Long titles are shortened to 50 characters at a whole word. If you make the guide again and it gets another title, its folder is renamed (unless the folder is open somewhere; then it keeps its name). In "Aufnahmen" a recording is called "Neue Aufnahme" until its guide is ready, then it takes the guide's title, and the notification says "Anleitung fertig: <title of the guide>".
- "Öffnen" in Einstellungen → "Aufnahmen" now works while the main window shows a result or an error, for example right after "Generieren" failed without internet: the message closes and the recording opens on the review screen. Before, the app refused with "Die Aufnahme kann nicht geöffnet werden, solange das Hauptfenster eine Meldung zeigt."
- When the server's answer to "Generieren" got lost or came back unreadable, the app now tries again instead of giving up, and tells the server it is the same recording, so the server can hand back the guide already being made instead of starting a second one.
- When a guide cannot be sent or made (no internet, a timeout, a server error), the start screen now says so in German, for example "Server nicht erreichbar. Prüfe die Verbindung und versuche es erneut." instead of an English message.
- An error report no longer carries the part of a guide title after its first space when a log line names the recording's folder, nor the internal id of a recording.
- More security updates for the libraries the app is built on, among them its network, JSON and async runtime libraries.
- Security updates for the libraries the app is built on: one app window can no longer read data meant for another window, links and files are opened without the risk of injected commands, and secure connections no longer trust a revoked certificate authority.
- On Windows, after a login page reloads (for example with an error message above the form), the next screenshot blacks out the password field where it is now, no longer also the spot where it was before, which could cover the user name field.
- While a recording is starting (opening the microphone can take a few seconds), the recording bar shows "Aufnahme startet..." and its stop and cancel buttons wait, so a second click no longer ends the recording at once with no steps.
- On the review screen, the row of steps is no longer cut off when the note about steps that could not be recorded and the "Art der Anleitung" picker show at the same time.
- On Windows, steps on a browser are no longer marked "Prüfen" just because a tab preview, a tooltip or a link preview appeared with the click.

## [0.21.0] - 2026-11-30

### Added

- Password fields are blacked out in the screenshots on Windows, including fields you did not click. A field is filled in before the screenshot is written, so no unmasked copy of a found field is saved. When the check cannot confirm a step, the step is marked for review (below). A password made visible with a "show password" button is no longer a password field and is not blacked out.
- The review screen marks steps with "Prüfen" when a password field could not be checked reliably, when the active window could not be found and the whole screen was captured instead, or when the list of open windows was incomplete, so a notification over the captured window may not be blacked out (with "Passwortfelder schwärzen" on or off). A recording made with an earlier version has every step marked. Generating needs the tick "Ich habe die markierten Schritte geprüft" first.
- On the review screen, click a step to open it enlarged. Drag a frame to black out an area ("Schwärzen"), or delete the step ("Schritt löschen"). Boxes are saved as you draw them, survive a restart, and can be removed until you generate. They are burned into the uploaded copy only: the screenshot files on your PC stay the originals. If a box cannot be applied, nothing is uploaded and you are taken back to the review screen. Deleting a step keeps the other steps' numbers and does not cut the audio, so what you said during that step is still sent. Press Esc or "Fertig" to close the enlarged step.
- Under "Einstellungen", a short note says what is sent when you generate, with a link to the full privacy text.
- Clicks in a program that runs with administrator rights, an installer or the Windows security prompt cannot be recorded. Instead of losing those steps without a word, the recording bar now says "Nicht aufgenommen" while such a window is in front, and the review screen shows "Nicht aufgenommen" with the program names at the place it happened, adding "(und der Klick danach)": Windows also withholds the click that leaves such a window, so that step is missing too. A recording with no steps at all says why. Nothing about it is uploaded.

### Changed

- The privacy note under "Einstellungen" and the privacy text now say how long the server keeps screenshots, transcripts and guides (until you delete the guide), and that the content of AI calls is not stored unless your company switches that on. Confirming "Schritt löschen" now says that what the step opened can still show in the next step's screenshot, so black it out there.
- On Windows, a screenshot now shows only the window you clicked in, together with its dialogs and menus, instead of the whole screen. The taskbar and other windows are no longer captured. Where a notification, the notification center, quick settings or another app's window lies over the captured one, that part is blacked out; overlays that let clicks through, such as a dictation bar, stay visible.
- To go back to the old behaviour, open "Einstellungen", set "Aufnahmebereich" to "Ganzer Bildschirm". Switch off "Passwortfelder schwärzen" to stop blacking out password fields; parts of other windows lying over the captured one are blacked out either way.
- On macOS nothing changes yet: the whole screen is captured and passwords are not blacked out.
- On Windows, an update now downloads as the regular installer instead of a zip archive. Nothing changes for you; it removes a library with known security flaws from the updater.

### Fixed

- On Windows, more of what other apps show over the captured window is blacked out: another program's context menu, the taskbar's live previews over an Explorer window, and the transparent edge of a notification, under which a password field is now checked too. When the list of open windows may have missed one, the step is marked for review. A click into another program's context menu that lies over the window now captures only that menu.
- On Windows, fewer steps are marked "Prüfen" after a click that opens a new page, switches a browser tab, opens a menu or moves a window, and the step after a login no longer shows a black bar where the password field used to be. The password field on the step where you submit the login stays blacked out, also when the page reacts before the screenshot is taken.
- After generating, the guide's PDF is saved next to the guide again. With the current server, no `guide.pdf` was saved.
- In a folder opened with "Aus Ordner generieren", a file such as `step_+3.png` is no longer taken for a step, and deleting a step also removes a second screenshot of the same number (`step_1.png` next to `step_01.png`), so it is not uploaded, and its step data with it, so no leftover blocks the upload.
- On Windows with more than one monitor, the recording bar now moves to the monitor you click on, so it stays in sight while you work on another monitor.
- When the connection drops while a guide is being generated, the recorder keeps asking the server for the result through further network errors instead of giving up after the first one, so a guide the server finished is still saved on your PC.
- On Windows, switching with Alt+Tab to a program that runs with administrator rights now shows "Nicht aufgenommen" on the recording bar and on the review screen, as switching by starting the program already did.

## [0.20.1] - 2026-10-25

### Changed

- When no sound arrives during a recording, the bar keeps showing the number of steps and the time; "Kein Ton" now appears below them instead of replacing them.

## [0.20.0] - 2026-10-25

### Added

- A recording that was never turned into a guide -- because the app was closed on the review screen, generating failed, or the app crashed after stopping -- is offered when the app starts. You can review it and generate it, or discard it. Recordings older than a week are not offered; they are still in their folder.

### Changed

- If the microphone is missing or will not open, the recording now starts anyway and captures the steps without narration. The bar shows "Kein Ton", as it already did when the microphone permission is missing.

### Fixed

- A short server outage or update no longer signs you out. The app says the server is unreachable and keeps trying; your sign-in stays saved.
- Generating could wait forever when a screenshot never finished saving. It now waits at most 15 seconds and goes ahead with the steps that were saved.
- After an error while stopping or generating, the app could keep thinking it was still busy, and an internal error in one part of the app could make every following action fail until the app was restarted. Both are fixed.

## [0.19.3] - 2026-10-25

### Fixed

- Closing the app's window left it running in the background, and opening it again then showed nothing. Closing the window now quits the app, and the next start opens it as usual.

## [0.19.2] - 2026-10-24

### Changed

- If signing in through the browser fails -- for example because security software on your computer blocks it -- the app now creates an error report for it, following your setting under Einstellungen: it asks first, sends it on its own, or does nothing. It is sent once you are signed in, for example through "Ohne Browser anmelden". Cancelling the sign-in or declining it in the browser creates no report.
- "Ohne Browser anmelden" stays. It was announced to stay for only one more version; it now stays until the reports show it is no longer needed.

### Fixed

- On a Mac, a guide could end with "PDF generation failed" although it had been created: when the server sent no PDF, the app tried to make one itself and could not. The guide now finishes as usual -- it is on the website and saved locally as markdown -- just without the PDF file in the folder.

### Removed

- The app no longer makes its own simpler PDF when the server's PDF is missing. The PDF always comes from the server.

## [0.19.1] - 2026-10-24

### Changed

- Clearer narration in your guides: the microphone recording is now converted to the format speech recognition needs with a proper filter. Before, high-pitched sounds such as "s" and "sch", and fan or keyboard noise, could turn into distortion in the speech range and cause misheard words.

### Fixed

- Opening the app while it was already running started a second copy. It now brings the running one to the front, or the recording bar during a recording.

### Security

- Updated the library that secures the app's connection to the server, closing a flaw in how it checks the start of an encrypted connection.

## [0.19.0] - 2026-10-19

### Added

- Beta versions on request: switch on **Beta-Versionen erhalten** under Einstellungen to receive new versions before everyone else. Switching it off again keeps your current version until the next regular version is higher -- an update never goes backwards.

### Changed

- Signing in now happens in your own web browser instead of a form inside the app, so your password manager can fill it in, and if you are already signed in on the website you only confirm. The app never sees your password. The old form is still there for one more version, behind "Ohne Browser anmelden", in case the browser cannot reach the app on your computer.

### Fixed

- After an error report was sent automatically, the "Fehlerbericht gesendet" notice with its number sometimes did not appear, although the report had arrived.
- Switching screens, for example right after signing in, could make the app raise an error report about itself.

## [0.18.0] - 2026-09-14

### Changed

- The macOS version is signed by cogniclone and approved by Apple. Until now macOS warned that the app came from an unidentified developer and had to be opened through a right-click the first time; it now opens by double-clicking like any other program, and the warning is gone.
- One-off after installing this version: macOS asks again for permission to record the screen, to see your clicks and key presses, and to use the microphone, and asks once for your login password. Apple ties those permissions to who signed the program, and that has changed. Existing switches under Systemeinstellungen -> Datenschutz & Sicherheit may still show CogniClone as allowed from the previous version -- remove that entry with the minus button if the app keeps asking. Updates after this one leave your permissions alone.

## [0.17.0] - 2026-09-08

### Fixed

- A recording no longer loses every step after one that failed. If a screenshot could not be taken -- which happened under fast clicking, when several full-screen captures ran at once -- the guide stopped at that point and everything after it was silently dropped. In one test 21 clicks became a guide with a single step, with nothing on screen to say so. All the screenshots that were taken now reach the guide, and their narration with them.
- CogniClone tells you when a step could not be captured. The review screen says how many of your actions are missing before you generate the guide, instead of presenting a short recording as a complete one.
- The first save in Einstellungen takes effect. Changing a setting while the window was still loading looked like it worked and then quietly reverted, so the setting you chose was not the one that got saved -- and on a freshly installed Mac the window could take seconds to load, which made this easy to hit. The controls now wait until your settings have loaded, and a save that fails says so and keeps the window open instead of closing as though it had worked.
- "Protokollverzeichnis" in Einstellungen names the folder the log files are actually in. On macOS it named a folder that did not exist. It is now shown rather than typed, with a button to open it, because it was never a setting you could change.
- A dropped connection during processing is described as what it is. The message said the connection was interrupted, which read as lost work, for two generations that both finished normally. It now says the connection is being restored and that processing continues.

### Changed

- A step is recorded from the screen you were working on, not from all your screens at once. With two monitors both were captured side by side into one wide image and then shrunk to fit, which left each screen at a quarter of its detail -- enough that the guide named the wrong application in a test. With one monitor nothing changes.
- The red click marker is a ring instead of a filled dot, and the drawn mouse pointer is gone. Both sat on top of the thing you had just clicked; in a test the name of the button was unreadable underneath them. The ring marks the same spot and leaves the button readable.
- While a guide is being generated, CogniClone shows how long it has been working, and says so explicitly if the server has been quiet for a while.

## [0.16.0] - 2026-09-05

### Added

- CogniClone can now send a report when something goes wrong, and asks first. A crash, a step that fails with an error the app cannot explain, or a fault in its own interface each offer to send a report -- a crash that ended the app asks the next time you start it. The dialog lists in plain words what the report contains before you decide, and shows you the exact text that would be sent if you want to read it. You can add a sentence about what you were doing, and the report gets a short number to quote if you write to us about it.
- A report contains the error message, where in the program it happened, the app version, your operating system and language, the last few hundred lines of the app's own log with file names, paths and addresses removed, and the settings that decide how a recording is processed. It never contains screenshots, sound, transcripts, the content of your guides, your e-mail address, your password or keys, or the name of your guides folder. Nothing is sent unless you agree to it, and closing the dialog means no.
- Reports go to the CogniClone server you are already signed in to, and to nothing else. If a report is created while you are signed out -- when the sign-in itself is what failed -- it waits on your machine and goes out after your next sign-in; the dialog offers to show you the file so you can send it by mail instead. A report that never gets sent is deleted after 30 days.
- Under Einstellungen, "Fehlerberichte" chooses between asking every time, sending automatically, and not collecting anything at all. Asking is the default. The dialog carries the same choice as a checkbox. An organisation can switch reports off for a whole installation, and the setting then says so.

## Older releases

- [0.15](docs/changelog/0.15.md)
- [0.13 to 0.14](docs/changelog/0.13-0.14.md)
- [0.12](docs/changelog/0.12.md)
- [0.7 to 0.11](docs/changelog/0.7-0.11.md)

[Unreleased]: https://github.com/wizi89/sop-recorder/compare/v0.20.1...HEAD
[0.20.1]: https://github.com/wizi89/sop-recorder/compare/v0.20.0...v0.20.1
[0.20.0]: https://github.com/wizi89/sop-recorder/compare/v0.19.3...v0.20.0
[0.19.3]: https://github.com/wizi89/sop-recorder/compare/v0.19.2...v0.19.3
[0.19.2]: https://github.com/wizi89/sop-recorder/compare/v0.19.1...v0.19.2
[0.19.1]: https://github.com/wizi89/sop-recorder/compare/v0.19.0...v0.19.1
[0.19.0]: https://github.com/wizi89/sop-recorder/compare/v0.18.0...v0.19.0
[0.18.0]: https://github.com/wizi89/sop-recorder/compare/v0.17.0...v0.18.0
[0.17.0]: https://github.com/wizi89/sop-recorder/compare/v0.16.0...v0.17.0
[0.16.0]: https://github.com/wizi89/sop-recorder/compare/v0.15.0...v0.16.0
