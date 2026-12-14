import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { useTranslation } from "../../hooks/useTranslation";
import type { TranslationKey } from "../../i18n";
import { formatBytes, formatDateTime } from "../../lib/format";
import type { RecordingEntry } from "../../lib/recordingFile";
import { openRecordingOnReview } from "../../lib/tauri";
import { FOCUS, Icon } from "./controls";

/** "Löschen" for a recording with a guide, "Verwerfen" for an unfinished one. */
export type Removal = "delete" | "discard";

/**
 * What a recording offers. A file from a newer app offers nothing; a broken
 * file only "Löschen"; a recording whose job runs only its guide folder.
 */
export function actionsOf(entry: RecordingEntry): {
  open: boolean;
  removal: Removal | null;
  folder: boolean;
} {
  if (entry.too_new) return { open: false, removal: null, folder: false };
  if (entry.broken) return { open: false, removal: "delete", folder: false };
  const running = entry.state === "processing";
  return {
    open: !running,
    removal: running ? null : entry.generated ? "delete" : "discard",
    folder: entry.guide_folder !== null,
  };
}

export function useEntryTitle() {
  const { t } = useTranslation();
  return (entry: RecordingEntry) => {
    if (entry.broken) return t("recordings.broken_title");
    if (entry.too_new) return t("recordings.too_new_title");
    return entry.title?.trim() || t("recordings.untitled");
  };
}

const BADGE: Record<RecordingEntry["state"], [TranslationKey, string]> = {
  not_sent: ["recordings.state_not_sent", "bg-warning-ink/12 text-warning-ink"],
  processing: ["recordings.state_processing", "bg-hover text-ink-secondary"],
  failed: ["recordings.state_failed", "bg-danger/12 text-danger"],
  // Teal for what passed (DESIGN: the Clickable Teal Rule).
  done: ["recordings.state_done", "bg-accent-soft text-accent-ink"],
};

function StateBadge({ entry }: { entry: RecordingEntry }) {
  const { t } = useTranslation();
  if (entry.too_new) return null;
  const [key, tone] = entry.broken
    ? (["recordings.state_broken", "bg-danger/12 text-danger"] as const)
    : BADGE[entry.state];
  return (
    <span
      className={`inline-flex h-5 shrink-0 items-center gap-1.5 rounded-full px-2 text-xs font-semibold whitespace-nowrap ${tone}`}
    >
      {entry.state === "processing" && !entry.broken && (
        <span
          aria-hidden="true"
          className="size-1.5 rounded-full bg-accent motion-safe:animate-pulse"
        />
      )}
      {t(key)}
    </span>
  );
}

const ACTION = `inline-flex h-7 shrink-0 cursor-pointer items-center rounded-row border-none bg-transparent px-2.5 text-xs font-semibold transition-colors duration-150 ${FOCUS}`;

/** The first line: the title, cut to one line, and the state on the right. */
function Head({ entry }: { entry: RecordingEntry }) {
  const titleOf = useEntryTitle();
  const title = titleOf(entry);
  return (
    <div className="flex min-w-0 items-center justify-between gap-3">
      <p
        className="min-w-0 truncate text-sm font-semibold text-ink"
        title={title}
      >
        {title}
      </p>
      <StateBadge entry={entry} />
    </div>
  );
}

/** Date, time and size, or for a file from a newer app what to do. */
function meta(
  entry: RecordingEntry,
  t: ReturnType<typeof useTranslation>["t"],
) {
  return [
    entry.too_new ? t("recordings.too_new") : formatDateTime(entry.started_at),
    formatBytes(entry.bytes),
  ]
    .filter(Boolean)
    .join(" · ");
}

/** One recording in "Alle Aufnahmen", with the actions its state allows. */
export function RecordingRow({
  entry,
  onRemove,
}: {
  entry: RecordingEntry;
  onRemove: (entry: RecordingEntry, removal: Removal) => void;
}) {
  const { t } = useTranslation();
  const titleOf = useEntryTitle();
  const actions = actionsOf(entry);
  const title = titleOf(entry);
  const folder = entry.guide_folder;
  return (
    <li className="bg-inset px-4 py-2.5">
      <Head entry={entry} />
      <div className="mt-1 flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
        <p className="min-w-0 text-xs text-ink-muted tabular-nums">
          {meta(entry, t)}
        </p>
        {(actions.open || actions.folder || actions.removal) && (
          <div className="-my-1 -mr-2 ml-auto flex items-center gap-0.5">
            {actions.open && (
              <button
                type="button"
                aria-label={`${t("recordings.open")}: ${title}`}
                onClick={() => void openRecordingOnReview(entry.id)}
                className={`${ACTION} text-accent-ink hover:bg-accent-soft`}
              >
                {t("recordings.open")}
              </button>
            )}
            {actions.folder && folder && (
              <button
                type="button"
                aria-label={`${t("recordings.guide_folder")}: ${title}`}
                title={t("recordings.guide_folder")}
                onClick={() =>
                  void revealItemInDir(folder).catch((e) =>
                    console.warn("Could not show the guide folder:", e),
                  )
                }
                className={`${ACTION} w-7 justify-center px-0 text-ink-muted hover:bg-hover hover:text-ink`}
              >
                <Icon size={16}>
                  <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
                </Icon>
              </button>
            )}
            {actions.removal && (
              <button
                type="button"
                aria-label={`${t(actions.removal === "delete" ? "recordings.delete" : "recordings.discard")}: ${title}`}
                onClick={() => onRemove(entry, actions.removal as Removal)}
                className={`${ACTION} text-danger hover:bg-danger/10`}
              >
                {t(
                  actions.removal === "delete"
                    ? "recordings.delete"
                    : "recordings.discard",
                )}
              </button>
            )}
          </div>
        )}
      </div>
    </li>
  );
}

/** A running or failed job at the top; a failed one with the server's text
 *  as is and "Erneut senden". */
export function JobRow({ entry }: { entry: RecordingEntry }) {
  const { t } = useTranslation();
  const titleOf = useEntryTitle();
  const failed = entry.state === "failed";
  return (
    <li className="bg-inset px-4 py-3">
      <Head entry={entry} />
      {failed && (
        <p className="mt-1.5 text-xs leading-normal text-ink-secondary select-text [overflow-wrap:anywhere]">
          {entry.server_text?.trim() || t("recordings.no_server_text")}
        </p>
      )}
      <div className="mt-1.5 flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
        <p className="text-xs text-ink-muted tabular-nums">
          {formatDateTime(entry.started_at)}
        </p>
        {failed && (
          <button
            type="button"
            aria-label={`${t("recordings.resend")}: ${titleOf(entry)}`}
            onClick={() => void openRecordingOnReview(entry.id)}
            className={`btn-primary ml-auto h-8 px-4 text-xs ${FOCUS}`}
          >
            {t("recordings.resend")}
          </button>
        )}
      </div>
    </li>
  );
}
