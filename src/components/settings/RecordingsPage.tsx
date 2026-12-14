import { useRef, useState } from "react";
import { useRecordings } from "../../hooks/useRecordings";
import { useTranslation } from "../../hooks/useTranslation";
import { formatBytes } from "../../lib/format";
import type { RecordingEntry } from "../../lib/recordingFile";
import { FOCUS, Status } from "./controls";
import {
  JobRow,
  RecordingRow,
  type Removal,
  useEntryTitle,
} from "./RecordingRow";
import { RemoveRecordingDialog } from "./RemoveRecordingDialog";

const LIST = "flex flex-col gap-0.5 overflow-hidden rounded-pane";
const LABEL = "mb-2 text-xs font-semibold text-ink-muted";

const RECORDINGS = <path d="M12 12H3M16 6H3M12 18H3M16 12l5 3-5 3z" />;
const ALERT = (
  <path d="M12 8v4M12 16h.01M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0z" />
);

/** A job the user should see at the top: it runs, or it failed. */
const isJob = (e: RecordingEntry) =>
  !e.broken && !e.too_new && (e.state === "processing" || e.state === "failed");

/**
 * "Aufnahmen", the recordings screen: the running and failed generation jobs
 * on top, then every recording on this machine, newest first, with what the
 * app keeps in total. Read again every few seconds while it is shown.
 */
export function RecordingsPage() {
  const { t } = useTranslation();
  const titleOf = useEntryTitle();
  const { list, failed, reload } = useRecordings();
  const [removing, setRemoving] = useState<{
    entry: RecordingEntry;
    removal: Removal;
  } | null>(null);
  const [notice, setNotice] = useState("");
  // Deleted here: gone from the page at once, before the next read confirms it.
  const [removed, setRemoved] = useState<string[]>([]);
  const allHeading = useRef<HTMLHeadingElement>(null);

  if (!list && failed) {
    return (
      <Status
        icon={ALERT}
        title={t("recordings.failed_title")}
        body={t("recordings.failed")}
        action={
          <button
            type="button"
            onClick={reload}
            className={`btn-secondary mt-4 h-9 px-5 text-sm ${FOCUS}`}
          >
            {t("recordings.retry")}
          </button>
        }
      />
    );
  }

  if (!list) {
    return (
      <div aria-busy="true">
        <span className="sr-only" role="status">
          {t("recordings.loading")}
        </span>
        <div aria-hidden="true" className={LIST}>
          {[55, 70, 45].map((w) => (
            <div key={w} className="bg-inset px-4 py-3">
              <div
                className="h-3.5 animate-pulse rounded-chip bg-ink/8 motion-reduce:animate-none"
                style={{ width: `${w}%` }}
              />
              <div className="mt-2 h-3 w-32 animate-pulse rounded-chip bg-ink/6 motion-reduce:animate-none" />
            </div>
          ))}
        </div>
      </div>
    );
  }

  const live = (
    <span className="sr-only" role="status">
      {notice}
    </span>
  );

  const shown = list.recordings.filter((e) => !removed.includes(e.id));
  if (shown.length === 0) {
    return (
      <>
        {live}
        <Status
          icon={RECORDINGS}
          title={t("recordings.empty_title")}
          body={t("recordings.empty")}
        />
      </>
    );
  }

  const jobs = shown.filter(isJob);
  const size = formatBytes(shown.reduce((sum, e) => sum + e.bytes, 0));
  return (
    <div>
      {live}
      <p className="mb-5 text-sm text-ink-secondary tabular-nums">
        {shown.length === 1
          ? t("recordings.summary_one", { size })
          : t("recordings.summary", { count: shown.length, size })}
      </p>

      {jobs.length > 0 && (
        <section aria-labelledby="recordings-sent" className="mb-6">
          <h2 id="recordings-sent" className={LABEL}>
            {t("recordings.sent")}
          </h2>
          <ul className={LIST}>
            {jobs.map((entry) => (
              <JobRow key={entry.id} entry={entry} />
            ))}
          </ul>
        </section>
      )}

      <section aria-labelledby="recordings-all">
        <h2
          id="recordings-all"
          ref={allHeading}
          tabIndex={-1}
          className={`${LABEL} outline-none`}
        >
          {t("recordings.all")}
        </h2>
        <ul className={LIST}>
          {shown.map((entry) => (
            <RecordingRow
              key={entry.id}
              entry={entry}
              onRemove={(e, removal) => setRemoving({ entry: e, removal })}
            />
          ))}
        </ul>
      </section>

      {removing && (
        <RemoveRecordingDialog
          entry={removing.entry}
          removal={removing.removal}
          fallbackFocus={allHeading}
          onCancel={() => setRemoving(null)}
          onRemoved={(entry) => {
            setRemoving(null);
            setRemoved((ids) => [...ids, entry.id]);
            setNotice(t("recordings.deleted", { title: titleOf(entry) }));
            reload();
          }}
        />
      )}
    </div>
  );
}
