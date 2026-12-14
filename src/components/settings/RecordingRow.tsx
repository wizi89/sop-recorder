import { useState } from "react";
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
 * What a recording offers. A file from a newer app offers nothing (the newer
 * app owns it); a broken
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
    // The badge says why such a file has no title.
    if (entry.broken || entry.too_new) return t("recordings.unknown_title");
    return entry.title?.trim() || t("recordings.untitled");
  };
}

/** The title for a button's name; an untitled recording adds its date, so
 *  two "Ohne Titel" rows do not share their button names. */
function useEntryName() {
  const titleOf = useEntryTitle();
  return (entry: RecordingEntry) => {
    const date = entry.title?.trim() ? null : formatDateTime(entry.started_at);
    return date ? `${titleOf(entry)}, ${date}` : titleOf(entry);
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
  const [key, tone] = entry.too_new
    ? (["recordings.state_too_new", "bg-hover text-ink-secondary"] as const)
    : entry.broken
      ? (["recordings.state_broken", "bg-danger/12 text-danger"] as const)
      : BADGE[entry.state];
  return (
    <span
      className={`inline-flex h-5 shrink-0 items-center gap-1.5 rounded-full px-2 text-xs font-semibold whitespace-nowrap ${tone}`}
    >
      {entry.state === "processing" && !entry.broken && !entry.too_new && (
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

/** The first line: the title, up to two lines, and the state on the right. */
function Head({ entry }: { entry: RecordingEntry }) {
  const titleOf = useEntryTitle();
  const title = titleOf(entry);
  return (
    // In a narrow pane the state wraps under the title rather than squeeze it.
    <div className="flex min-w-0 flex-wrap items-start justify-between gap-x-3 gap-y-1">
      <p
        className="line-clamp-2 min-w-40 flex-1 pt-px text-sm leading-snug font-semibold break-words text-ink"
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
  onRemove: (
    entry: RecordingEntry,
    removal: Removal,
    opener: HTMLElement,
  ) => void;
}) {
  const { t } = useTranslation();
  const nameOf = useEntryName();
  const actions = actionsOf(entry);
  const title = nameOf(entry);
  const folder = entry.guide_folder;
  // A failed recording is opened to be sent again: one action, one name.
  const open = t(
    entry.state === "failed" ? "recordings.resend" : "recordings.open",
  );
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
                aria-label={`${open}: ${title}`}
                title={t("recordings.open_hint")}
                onClick={() => void openRecordingOnReview(entry.id)}
                className={`${ACTION} text-accent-ink hover:bg-accent-soft`}
              >
                {open}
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
                onClick={(e) =>
                  onRemove(entry, actions.removal as Removal, e.currentTarget)
                }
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

/** Server texts longer than this are cut to three lines until asked for. */
const LONG_TEXT = 200;

/** The server's text of a failed job, as is; a long one (a stack trace) is
 *  cut to three lines with "Mehr anzeigen". */
function ServerText({ text }: { text: string }) {
  const { t } = useTranslation();
  const [whole, setWhole] = useState(false);
  const long = text.length > LONG_TEXT;
  return (
    <div className="mt-1.5">
      <p
        className={`text-xs leading-normal whitespace-pre-line text-ink-secondary select-text [overflow-wrap:anywhere] ${long && !whole ? "line-clamp-3" : ""}`}
      >
        {text}
      </p>
      {long && (
        <button
          type="button"
          aria-expanded={whole}
          onClick={() => setWhole((w) => !w)}
          className={`-mx-1 mt-0.5 cursor-pointer rounded-chip border-none bg-transparent px-1 text-xs font-semibold text-accent-ink hover:underline ${FOCUS}`}
        >
          {t(whole ? "recordings.less" : "recordings.more")}
        </button>
      )}
    </div>
  );
}

/** A running or failed job at the top; a failed one with the server's text
 *  as is and "Erneut senden". */
export function JobRow({ entry }: { entry: RecordingEntry }) {
  const { t } = useTranslation();
  const nameOf = useEntryName();
  const failed = entry.state === "failed";
  return (
    <li className="bg-inset px-4 py-3">
      <Head entry={entry} />
      {failed && (
        <ServerText
          text={entry.server_text?.trim() || t("recordings.no_server_text")}
        />
      )}
      <div className="mt-1.5 flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
        <p className="text-xs text-ink-muted tabular-nums">
          {formatDateTime(entry.started_at)}
        </p>
        {failed && (
          <button
            type="button"
            aria-label={`${t("recordings.resend")}: ${nameOf(entry)}`}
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
