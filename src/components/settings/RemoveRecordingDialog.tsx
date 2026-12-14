import { useEffect, useRef, useState } from "react";
import { useTranslation } from "../../hooks/useTranslation";
import type { TranslationKey } from "../../i18n";
import { deleteRecording, type RecordingEntry } from "../../lib/recordingFile";
import { FOCUS } from "./controls";
import { type Removal, useEntryTitle } from "./RecordingRow";

/**
 * The refusals `delete_recording` can give, as the backend words them
 * (`review_file.rs`), and the key that says the same in the UI. Anything
 * else (a missing data folder, a file system error) gets the fallback; the
 * raw text goes only to the log.
 */
const REFUSALS: Record<string, TranslationKey> = {
  "Die Aufnahme läuft noch.": "recordings.refused_recording",
  "Die Anleitung wird gerade erzeugt.": "recordings.refused_job_runs",
  "Die Aufnahme ist gerade zur Prüfung geöffnet.":
    "recordings.refused_under_review",
};

/**
 * The confirmation before a recording deletion (ADR-0007 point 3): the
 * recording is gone for good and its guide cannot be made again from the
 * original data, while a guide in the output folder and on the server stays.
 * Cancel holds the first focus; a refused deletion keeps the dialog open with
 * the reason in German (`REFUSALS`). Where the focus goes afterwards is the
 * page's call.
 */
export function RemoveRecordingDialog({
  entry,
  removal,
  onCancel,
  onRemoved,
}: {
  entry: RecordingEntry;
  removal: Removal;
  onCancel: () => void;
  onRemoved: (entry: RecordingEntry) => void;
}) {
  const { t } = useTranslation();
  const titleOf = useEntryTitle();
  const dialog = useRef<HTMLDialogElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<TranslationKey | null>(null);

  useEffect(() => {
    const d = dialog.current;
    if (d && !d.open) d.showModal();
    cancel.current?.focus();
  }, []);

  const confirm = async () => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await deleteRecording(entry.id);
      onRemoved(entry);
    } catch (e) {
      console.warn("Aufnahme nicht gelöscht:", e);
      setError(REFUSALS[String(e)] ?? "recordings.delete_failed");
      setBusy(false);
    }
  };

  const title = titleOf(entry);
  const discard = removal === "discard";
  return (
    <dialog
      ref={dialog}
      aria-labelledby="remove-recording-title"
      aria-describedby="remove-recording-body"
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) onCancel();
      }}
      // A second Escape closes a modal dialog despite preventDefault; the
      // page must not keep a closed dialog mounted.
      onClose={() => onCancel()}
      className="dialog-pop m-auto w-[min(400px,calc(100vw-2rem))] rounded-pane bg-pane p-5 text-ink shadow-float backdrop:bg-black/50"
    >
      <h2
        id="remove-recording-title"
        className="text-base leading-snug font-semibold text-ink [overflow-wrap:anywhere]"
      >
        {t(
          discard ? "recordings.confirm_discard" : "recordings.confirm_delete",
          { title },
        )}
      </h2>
      <div
        id="remove-recording-body"
        className="mt-3 flex flex-col gap-2 text-sm leading-normal"
      >
        <p className="text-ink">
          {t(
            discard
              ? "recordings.confirm_gone_unfinished"
              : "recordings.confirm_gone",
          )}
        </p>
        <p className="text-ink-secondary">
          {t(
            entry.generated
              ? "recordings.confirm_guide_stays"
              : "recordings.confirm_guide_stays_if_any",
          )}
        </p>
      </div>
      {error && (
        <p
          role="alert"
          className="mt-3 rounded-control bg-danger/10 px-3 py-2 text-xs leading-normal text-danger [overflow-wrap:anywhere]"
        >
          {t(error)}
        </p>
      )}
      <div className="mt-5 flex flex-wrap justify-end gap-2">
        <button
          ref={cancel}
          type="button"
          onClick={onCancel}
          disabled={busy}
          className={`btn-secondary h-9 px-5 text-sm disabled:opacity-60 ${FOCUS}`}
        >
          {t("settings.cancel")}
        </button>
        <button
          type="button"
          onClick={() => void confirm()}
          aria-disabled={busy}
          className={`h-9 cursor-pointer rounded-full border-none bg-danger px-5 text-sm font-semibold text-on-accent transition-colors duration-150 hover:bg-danger-hover aria-disabled:opacity-60 ${FOCUS}`}
        >
          {busy
            ? t("recordings.deleting")
            : t(discard ? "recordings.discard" : "recordings.delete")}
        </button>
      </div>
    </dialog>
  );
}
