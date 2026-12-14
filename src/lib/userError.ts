/**
 * The German text the start screen shows for a failed generation.
 *
 * The Rust side returns its errors as English strings (`network/upload.rs`,
 * `network/jobs.rs`, `network/sse.rs`, `network/export.rs`,
 * `commands/generate.rs`). They stay English there because they go into the
 * log and the error report as they are; this is the one place they become UI
 * text. `state.error` keeps the raw string, so `parseRateLimit`, `isReportable`
 * and the error report still see the original.
 */
import { t, type TranslationKey } from "../i18n";

/** English `Err` prefixes from Rust, each mapped to its German text. */
const KNOWN: ReadonlyArray<[RegExp, TranslationKey]> = [
  [/^Server not reachable/, "network.connection_failed"],
  [/^Request timed out/, "network.timeout"],
  [/^Generation already in progress/, "network.busy"],
  [/^PII blocked/, "network.pii_blocked"],
  [/^Server closed connection/, "network.server_closed"],
  [
    /^(Generation job .* did not complete|Poll failed|Poll parse error)/,
    "network.poll_failed",
  ],
  [
    /^(PDF download|Failed to (read|write) PDF|pdf_url is not an API path)/,
    "network.save_failed",
  ],
  [
    /^(Server error \(|Server accepted the upload without a job id|server returned |unexpected status )/,
    "network.server_error",
  ],
  [/^(Upload failed|HTTP client error|Stream error)/, "network.upload_failed"],
];

/** A server refusal: `(413 Payload Too Large) <German message>`. */
const SERVER_REFUSAL = /^\(\d{3}[^)]*\) /;

/**
 * Text that is already German: the server's own messages (the contract says
 * they are German) and the few errors Rust words in German. Only the part
 * before the first colon is judged, so an English error that wraps a path
 * (`Failed to read C:\Users\Jürgen\...`) or a German OS error stays English
 * to this check and gets the generic text.
 */
const GERMAN =
  /[äöüÄÖÜß„]|\b(der|die|das|deine?|nicht|bitte|ist|und|wurde|konnte|keine?|erkannt|abgebrochen|abgelaufen)\b/i;

export function userErrorText(raw: string): string {
  if (SERVER_REFUSAL.test(raw)) return raw.replace(SERVER_REFUSAL, "");
  const hit = KNOWN.find(([re]) => re.test(raw));
  if (hit) return t(hit[1]);
  if (GERMAN.test(raw.split(":")[0])) return raw;
  return t("error.generic");
}
