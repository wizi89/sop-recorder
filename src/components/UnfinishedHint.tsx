import { useRecordings } from "../hooks/useRecordings";
import { useTranslation } from "../hooks/useTranslation";
import type { RecordingEntry } from "../lib/recordingFile";
import { openSettingsWindow } from "../lib/settingsWindow";

/** A recording that waits for the user: never sent, or its job failed. A
 *  running job needs nothing from them, and a broken or too new file cannot
 *  be picked up. */
const waits = (e: RecordingEntry) =>
  !e.broken && !e.too_new && (e.state === "not_sent" || e.state === "failed");

/**
 * The start screen's hint, shown as long as a recording waits for the user.
 * It renders into a status region the start screen always keeps, so it is
 * announced when it appears. On light, the link takes the darker teal: Ink
 * Teal on the red tint stays under 4.5:1.
 * "Anzeigen" opens the Aufnahmen page. The list is read every few seconds, so
 * a job that failed while the app was closed shows once the catch-up at start
 * has saved its failure.
 */
export function UnfinishedHint({ active }: { active: boolean }) {
  const { t } = useTranslation();
  const { list } = useRecordings(active);
  const waiting = list?.recordings.filter(waits) ?? [];
  if (!active || waiting.length === 0) return null;

  const failed = waiting.some((e) => e.state === "failed");
  const [first] = waiting;
  const title = first.title?.trim() || t("recordings.untitled");
  const text =
    waiting.length > 1
      ? t(failed ? "hint.many_failed" : "hint.many", { count: waiting.length })
      : t(failed ? "hint.failed_one" : "hint.not_sent_one", { title });

  return (
    <div
      className={`mt-2 flex items-center gap-2.5 rounded-control px-3 py-2 text-xs leading-snug text-ink ${
        failed ? "bg-danger/10" : "bg-warning-soft"
      }`}
    >
      <svg
        aria-hidden="true"
        width="16"
        height="16"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.75"
        strokeLinecap="round"
        strokeLinejoin="round"
        className={`shrink-0 ${failed ? "text-danger" : "text-warning-ink"}`}
      >
        <path d="M12 8v4M12 16h.01M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0z" />
      </svg>
      <p className="min-w-0 flex-1 [overflow-wrap:anywhere]">{text}</p>
      <button
        type="button"
        onClick={() => void openSettingsWindow("recordings")}
        className="-my-1 shrink-0 cursor-pointer rounded-chip border-none bg-transparent px-1.5 py-1 font-semibold text-accent-ink-hover hover:underline dark:text-accent-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent-ink"
      >
        {t("hint.show")}
      </button>
    </div>
  );
}
