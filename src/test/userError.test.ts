import { describe, expect, it } from "vitest";
import de from "../i18n/de";
import { t } from "../i18n";
import { userErrorText } from "../lib/userError";

const germanTexts = new Set<string>(Object.values(de));

describe("userErrorText", () => {
  // Every English `Err` the upload, generate, job-poll, stream and PDF save
  // paths return, as the Rust side formats it.
  const english: Array<[string, string]> = [
    ["network/upload.rs", "HTTP client error: builder error"],
    ["network/upload.rs", "Request timed out (300s)"],
    ["network/upload.rs", "Server not reachable. Check your connection."],
    ["network/upload.rs", "Upload failed: error sending request"],
    ["network/upload.rs", "Server error (502): <html>Bad Gateway</html>"],
    [
      "network/upload.rs",
      'Server accepted the upload without a job id (202): {"x":1}',
    ],
    ["network/jobs.rs", "Poll failed: connection reset"],
    ["network/jobs.rs", "Poll parse error: expected value at line 1"],
    ["network/jobs.rs", "server returned 500 Internal Server Error"],
    ["network/jobs.rs", "unexpected status 'weird'"],
    [
      "network/jobs.rs",
      "Generation job abc did not complete after 120 poll attempts (last: Poll failed: x)",
    ],
    ["network/sse.rs", "Stream error: error decoding response body"],
    ["network/sse.rs", "PII blocked"],
    ["network/sse.rs", "Server closed connection without sending a result"],
    ["network/export.rs", "pdf_url is not an API path: http://evil"],
    ["network/export.rs", "PDF download request failed: timeout"],
    [
      "network/export.rs",
      "PDF download returned 401 and no session to refresh",
    ],
    ["network/export.rs", "PDF download returned status 404 Not Found"],
    ["network/export.rs", "Failed to read PDF response body: eof"],
    ["network/export.rs", "Failed to write PDF file: access denied"],
    ["commands/generate.rs", "Generation already in progress"],
    ["commands/generate.rs", "Not logged in"],
    ["commands/generate.rs", "No recording folder"],
    ["commands/generate/inputs.rs", "Audio file not found"],
    [
      "commands/generate/inputs.rs",
      "Failed to read audio file: Der Prozess kann nicht auf die Datei zugreifen.",
    ],
    [
      "commands/generate/inputs.rs",
      "Failed to read C:\\Users\\Jürgen\\Die Anleitung\\screenshots: Das System kann den Pfad nicht finden.",
    ],
    [
      "commands/generate/save.rs",
      "Failed to save markdown: Zugriff verweigert",
    ],
    [
      "commands/generate/redact.rs",
      "Failed to read screenshot C:\\Users\\Jürgen\\1.png: nicht gefunden",
    ],
    ["network/jobs.rs", "Generation failed on server"],
    ["unknown", "Something nobody mapped went wrong"],
  ];

  it.each(english)("maps the English error from %s to German: %s", (_, raw) => {
    const shown = userErrorText(raw);
    expect(germanTexts.has(shown)).toBe(true);
    expect(shown).not.toBe(raw);
  });

  it("maps the offline failure to the connection text", () => {
    expect(userErrorText("Server not reachable. Check your connection.")).toBe(
      t("network.connection_failed"),
    );
  });

  it("maps an unknown English error to the generic German text", () => {
    expect(userErrorText("Something nobody mapped went wrong")).toBe(
      t("error.generic"),
    );
  });

  it("shows only the message of a server refusal", () => {
    expect(
      userErrorText(
        "(413 Payload Too Large) Die Aufnahme ist zu groß für den Server.",
      ),
    ).toBe("Die Aufnahme ist zu groß für den Server.");
  });

  it.each([
    "Sitzung abgelaufen. Bitte erneut anmelden.",
    "Die Anleitung ist fertig, konnte aber nicht gespeichert werden.",
    "Personenbezogene Daten erkannt.",
    "Keine aktive Aufnahme",
    "Kein Ergebnis vom Server erhalten.",
    "Dein Konto fehlt.",
    "Deine Aufnahme konnte nicht verarbeitet werden.",
    "Bitte aktualisiere den Recorder auf die neueste Version.",
  ])("passes German text through unchanged: %s", (raw) => {
    expect(userErrorText(raw)).toBe(raw);
  });
});
