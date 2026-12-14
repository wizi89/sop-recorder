import {
  type ReactNode,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from "react";
import { listen } from "@tauri-apps/api/event";
import { useRecordings } from "../../hooks/useRecordings";
import { useTranslation } from "../../hooks/useTranslation";
import { formatBytes } from "../../lib/format";
import type { RecordingEntry } from "../../lib/recordingFile";
import { safeUnlisten } from "../../lib/safeUnlisten";
import { OPEN_REFUSED_EVENT, type OpenRefused } from "../../lib/tauri";
import { FOCUS, Icon, Status } from "./controls";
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

type Notice = { text: string; n: number; failed?: boolean };

/**
 * After a change on the list, one line at the bottom says what happened and
 * stays until closed or replaced (DESIGN: Notice). The region is always there,
 * so a screen reader announces each new line.
 */
function Notice({
  notice,
  onClose,
  closeRef,
}: {
  notice: Notice | null;
  onClose: () => void;
  closeRef: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation();
  return (
    <div
      role="status"
      className="pointer-events-none fixed inset-x-0 bottom-4 z-10 flex justify-center px-4"
    >
      {notice && (
        <div
          key={notice.n}
          className={`pop-in pointer-events-auto flex max-w-[560px] items-center gap-2 rounded-pane py-1.5 pr-1.5 pl-4 text-sm shadow-float ${
            notice.failed ? "bg-pane text-danger" : "bg-ink text-pane"
          }`}
        >
          <span className="min-w-0 [overflow-wrap:anywhere]">
            {notice.text}
          </span>
          <button
            ref={closeRef}
            type="button"
            aria-label={t("recordings.close_notice")}
            onClick={onClose}
            className={`flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-row border-none bg-transparent opacity-70 hover:bg-hover/20 hover:opacity-100 ${FOCUS}`}
          >
            <Icon size={16}>
              <path d="M18 6 6 18M6 6l12 12" />
            </Icon>
          </button>
        </div>
      )}
    </div>
  );
}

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
  const [notice, setNotice] = useState<Notice | null>(null);
  // Deleted here: gone from the page at once, before the next read confirms it.
  const [removed, setRemoved] = useState<string[]>([]);
  const allHeading = useRef<HTMLHeadingElement>(null);
  const allList = useRef<HTMLUListElement>(null);
  const noticeClose = useRef<HTMLButtonElement>(null);
  // Where the focus goes once the dialog is gone and the page is no longer
  // inert behind it.
  const focusNext = useRef<(() => void) | null>(null);

  // The main window would not open a recording ("Öffnen", "Erneut senden"):
  // its reason goes in the notice.
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void listen<OpenRefused>(OPEN_REFUSED_EVENT, (e) =>
      setNotice((n) => ({
        text: e.payload.reason,
        n: (n?.n ?? 0) + 1,
        failed: true,
      })),
    ).then((fn) => {
      if (cancelled) safeUnlisten(fn);
      else unlisten = fn;
    });
    return () => {
      cancelled = true;
      if (unlisten) safeUnlisten(unlisten);
      unlisten = undefined;
    };
  }, []);

  useEffect(() => {
    if (removing || !focusNext.current) return;
    focusNext.current();
    focusNext.current = null;
  });

  const shown = list?.recordings.filter((e) => !removed.includes(e.id)) ?? [];

  const opener = useRef<HTMLElement | null>(null);
  const remove = (
    entry: RecordingEntry,
    removal: Removal,
    from: HTMLElement,
  ) => {
    opener.current = from;
    setRemoving({ entry, removal });
  };
  const cancel = () => {
    const from = opener.current;
    focusNext.current = () => from?.focus();
    setRemoving(null);
  };
  const removedOne = (gone: RecordingEntry) => {
    const at = shown.findIndex((e) => e.id === gone.id);
    // The row that took its place, else the one above, else the list.
    focusNext.current = () => {
      const rows = allList.current?.querySelectorAll("li");
      const row = rows?.length ? rows[Math.min(at, rows.length - 1)] : null;
      const target =
        row?.querySelector("button") ??
        allHeading.current ??
        noticeClose.current;
      target?.focus();
    };
    setRemoving(null);
    setRemoved((ids) => [...ids, gone.id]);
    setNotice((n) => ({
      text: t("recordings.deleted", { title: titleOf(gone) }),
      n: (n?.n ?? 0) + 1,
    }));
    reload();
  };

  const notices = (
    <Notice
      notice={notice}
      onClose={() => setNotice(null)}
      closeRef={noticeClose}
    />
  );

  let body: ReactNode;
  if (!list && failed) {
    body = (
      <Status
        alert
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
  } else if (!list) {
    body = (
      <>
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
      </>
    );
  } else if (shown.length === 0) {
    body = (
      <Status
        icon={RECORDINGS}
        title={t("recordings.empty_title")}
        body={t("recordings.empty")}
      />
    );
  } else {
    const jobs = shown.filter(isJob);
    const size = formatBytes(shown.reduce((sum, e) => sum + e.bytes, 0));
    body = (
      <>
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
            className={`${LABEL} rounded-chip ${FOCUS}`}
          >
            {t("recordings.all")}
          </h2>
          <ul ref={allList} className={LIST}>
            {shown.map((entry) => (
              <RecordingRow key={entry.id} entry={entry} onRemove={remove} />
            ))}
          </ul>
        </section>
      </>
    );
  }

  return (
    // Room under the list, so the notice never covers the last row.
    <div className={notice ? "pb-12" : undefined}>
      {body}
      {notices}
      {removing && (
        <RemoveRecordingDialog
          key={removing.entry.id}
          entry={removing.entry}
          removal={removing.removal}
          onCancel={cancel}
          onRemoved={removedOne}
        />
      )}
    </div>
  );
}
