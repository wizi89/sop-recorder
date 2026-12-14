import { useCallback, useMemo, useRef, useState } from "react";
import { useTranslation } from "../hooks/useTranslation";
import type { RedactionBox } from "../lib/tauri";
import type { RecordingRef } from "../lib/recordingFile";
import { useReviewLoad } from "./review/useReviewLoad";
import { recordingKey, reviewSource } from "./review/reviewSource";
import { StepEditor, boxKey, hasBox, type Thumb } from "./StepEditor";
import { ReviewThumb } from "./ReviewThumb";
import { LimboCard, limboApps } from "./Limbo";
import { limbos, type UnrecordedVisit } from "../lib/limbos";
import { formatElapsed } from "../hooks/useElapsedTime";
import { PipelineSelector } from "./PipelineSelector";

interface ReviewScreenProps {
  recording: RecordingRef;
  /** Count captured during the recording (from the live telemetry hook). */
  captureCount: number;
  /**
   * Elapsed recording duration in whole seconds at the moment Stop was clicked.
   * Zero when reviewing a folder picked from disk, which has no live timing --
   * the summary then reports the count alone rather than "00:00 Min".
   */
  elapsedSec: number;
  /**
   * Captures that failed during this recording. Non-zero means the user did
   * more than the guide will show, so it is said plainly here rather than left
   * for them to notice a missing step later.
   */
  failedCaptures?: number;
  /** Why the last upload was refused because of the boxes (D5). */
  uploadError?: string | null;
  onConfirm: () => void;
  onCancel: () => void;
  /** "Später": back to the start screen, the recording file kept. */
  onLater?: () => void;
}

type BoxesByStep = Record<number, RedactionBox[]>;

function toBoxesByStep(
  steps: Record<string, RedactionBox[]> | undefined,
): BoxesByStep {
  const out: BoxesByStep = {};
  for (const [k, v] of Object.entries(steps ?? {})) out[Number(k)] = v;
  return out;
}

export function ReviewScreen({
  recording,
  captureCount,
  elapsedSec,
  failedCaptures = 0,
  uploadError = null,
  onConfirm,
  onCancel,
  onLater,
}: ReviewScreenProps) {
  const { t } = useTranslation();
  const [thumbs, setThumbs] = useState<Thumb[]>([]);
  // Read by the queued operations, which outlive the render that queued them.
  const thumbsRef = useRef<Thumb[]>([]);
  thumbsRef.current = thumbs;
  /** Screenshots when the screen opened; the failed-capture total keeps it (D6). */
  const [openedWith, setOpenedWith] = useState(0);
  const [deletedCount, setDeletedCount] = useState(0);
  const [reviewed, setReviewed] = useState(false);
  /** When each step was taken, to place the limbos between them. */
  const [times, setTimes] = useState<Record<number, number>>({});
  const [visits, setVisits] = useState<UnrecordedVisit[]>([]);

  const [stored, setStored] = useState<BoxesByStep>({});
  const [desired, setDesired] = useState<BoxesByStep>({});
  // Two box changes before the next render must both land (#58).
  const desiredRef = useRef<BoxesByStep>({});
  desiredRef.current = desired;
  const [failedSaves, setFailedSaves] = useState<Record<number, string>>({});
  const [leftovers, setLeftovers] = useState<number[]>([]);
  const [unreadable, setUnreadable] = useState<string | null>(null);
  const [opError, setOpError] = useState<string | null>(null);
  // The refusal came from the last Generate; a later successful delete, reset
  // or resync may have fixed its cause. A new Generate remounts this screen.
  const [refusalCleared, setRefusalCleared] = useState(false);
  const [pending, setPending] = useState(0);
  const queue = useRef<Promise<void>>(Promise.resolve());

  const [openStep, setOpenStep] = useState<number | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  // "Verwerfen" on a recording file deletes it for good (ADR-0007).
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const [natural, setNatural] = useState<
    Record<number, { w: number; h: number }>
  >({});

  const key = recordingKey(recording);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` is the recording
  const source = useMemo(() => reviewSource(recording), [key]);
  const { loading, error } = useReviewLoad(source, key, (load) => {
    const boxes = toBoxesByStep(load.loaded.steps);
    setThumbs(load.thumbs);
    setOpenedWith(load.thumbs.length);
    setTimes(load.times);
    setVisits(load.visits);
    setStored(boxes);
    setDesired(boxes);
    setLeftovers(load.loaded.leftover_steps ?? []);
    setUnreadable(load.loaded.unreadable ?? null);
  });

  /** Saves, deletes and the reset run one at a time, in order (D5). */
  const enqueue = useCallback((op: () => Promise<void>) => {
    setPending((n) => n + 1);
    queue.current = queue.current
      .then(op)
      .catch(() => {})
      .finally(() => setPending((n) => n - 1));
  }, []);

  const saveStep = useCallback(
    (step: number, list: RedactionBox[]) => {
      enqueue(async () => {
        try {
          const now = await source.saveBoxes(step, list);
          setStored((s) => ({ ...s, [step]: now }));
          setFailedSaves((f) => {
            const { [step]: _, ...rest } = f;
            return rest;
          });
        } catch (e) {
          setFailedSaves((f) => ({ ...f, [step]: String(e) }));
        }
      });
    },
    [enqueue, source],
  );

  /** `change` gets the latest list, not this render's, so no change is lost. */
  const setStepBoxes = (
    step: number,
    change: (list: RedactionBox[]) => RedactionBox[],
  ) => {
    const before = desiredRef.current[step] ?? [];
    const next = change(before);
    if (next === before) return;
    desiredRef.current = { ...desiredRef.current, [step]: next };
    setDesired((d) => ({ ...d, [step]: next }));
    saveStep(step, next);
  };

  /** After a delete failed, the disk decides what is left (D5). */
  const resync = useCallback(async () => {
    try {
      const present = new Set(await source.presentSteps());
      const gone = thumbsRef.current.filter((x) => !present.has(x.step)).length;
      setThumbs((ts) => ts.filter((x) => present.has(x.step)));
      setDeletedCount((n) => n + gone);
      const loaded = await source.boxes();
      setLeftovers(loaded.leftover_steps ?? []);
      setUnreadable(loaded.unreadable ?? null);
      setRefusalCleared(true);
    } catch (e) {
      setOpError(String(e));
    }
  }, [source]);

  const removeStep = useCallback(
    (step: number) => {
      enqueue(async () => {
        try {
          await source.deleteStep(step);
          setOpError(null);
          setRefusalCleared(true);
          if (thumbsRef.current.some((x) => x.step === step)) {
            setDeletedCount((n) => n + 1);
          }
          setThumbs((ts) => ts.filter((x) => x.step !== step));
          setLeftovers((l) => l.filter((n) => n !== step));
          for (const set of [setStored, setDesired]) {
            set((s) => {
              const { [step]: _, ...rest } = s;
              return rest;
            });
          }
          setFailedSaves((f) => {
            const { [step]: _, ...rest } = f;
            return rest;
          });
          setOpenStep((o) => (o === step ? null : o));
        } catch (e) {
          setOpError(t("review.delete_failed", { n: step, error: String(e) }));
          await resync();
        }
      });
    },
    [enqueue, source, resync, t],
  );

  const reset = useCallback(() => {
    enqueue(async () => {
      try {
        await source.resetBoxes();
        setStored({});
        setDesired({});
        setFailedSaves({});
        setOpError(null);
        setRefusalCleared(true);
        const loaded = await source.boxes();
        setLeftovers(loaded.leftover_steps ?? []);
        setUnreadable(loaded.unreadable ?? null);
      } catch (e) {
        setOpError(t("review.reset_failed", { error: String(e) }));
      }
    });
  }, [enqueue, source, t]);

  const markedCount = thumbs.filter((thumb) => thumb.marked).length;
  const failedSteps = Object.keys(failedSaves).map(Number);
  const blocked =
    // Generate from a recording file comes with its own ticket (#179).
    recording.kind === "file" ||
    loading ||
    error !== null ||
    thumbs.length === 0 ||
    (markedCount > 0 && !reviewed) ||
    pending > 0 ||
    failedSteps.length > 0 ||
    leftovers.length > 0 ||
    unreadable !== null;
  const count = loading ? captureCount : thumbs.length;
  const open = thumbs.find((x) => x.step === openStep) ?? null;
  const rows = limbos(
    thumbs.map((x) => ({
      step: x.step,
      timestamp_seconds: times[x.step] ?? 0,
    })),
    visits,
  );
  const limboAfter = (after: number | null) =>
    rows
      .filter((r) => r.after === after)
      .map((r) => <LimboCard key={`limbo-${after}`} limbo={r} />);

  return (
    <div className="relative flex flex-col h-full bg-inset">
      {/* `contents` keeps the flex layout; `inert` keeps focus and clicks out
          of the screen behind the open step (#58). */}
      <div className="contents" inert={open !== null}>
        {/* One scroll for everything above the buttons, so no control can
            hide in a region of its own when the window is short. */}
        <div className="min-h-0 flex-1 overflow-y-auto">
          <div className="px-4 pt-4 pb-2">
            <p className="text-ink-secondary text-sm font-semibold">
              {t("review.title")}
            </p>
            <p className="text-ink-muted mt-1" style={{ fontSize: "0.75rem" }}>
              {/* Once thumbnails load they are the ground truth for the count; a
              folder picked from disk has no live capture telemetry at all. */}
              {elapsedSec > 0
                ? t("review.summary", {
                    count,
                    elapsed: formatElapsed(elapsedSec),
                  })
                : t("review.summary_count_only", { count })}
              {deletedCount > 0 &&
                ` (${t("review.deleted_steps", { count: deletedCount })})`}
            </p>
            {!loading && thumbs.length === 0 && rows.length > 0 && (
              <p className="mt-2 text-xs text-warning-ink/90">
                {t("review.no_steps_unrecorded", {
                  apps: limboApps(t, rows[0].windows),
                })}
              </p>
            )}
            {failedCaptures > 0 && (
              <p
                className="mt-2 rounded px-2 py-1.5 leading-snug bg-warning-ink/6 border border-warning-ink/15 text-warning-ink/90"
                style={{ fontSize: "0.6875rem" }}
              >
                {t("review.failed_captures", {
                  count: failedCaptures,
                  total: (loading ? captureCount : openedWith) + failedCaptures,
                })}
              </p>
            )}
            {[
              uploadError &&
                !refusalCleared &&
                t("review.upload_refused", { error: uploadError }),
              opError,
              ...failedSteps.map((n) =>
                t("review.redact_save_failed", { n, error: failedSaves[n] }),
              ),
            ]
              .filter(Boolean)
              .map((msg) => (
                <p
                  key={String(msg)}
                  role="alert"
                  className="mt-2 text-xs text-danger"
                >
                  {msg}
                </p>
              ))}
            {unreadable !== null && (
              <div
                role="alert"
                className="mt-2 flex flex-col gap-1.5 text-xs text-danger"
              >
                <p>{t("review.unreadable", { error: unreadable })}</p>
                {confirmReset ? (
                  <div className="flex gap-2 items-center">
                    <span>{t("review.reset_confirm")}</span>
                    <button
                      className="btn-secondary px-2 py-1 text-xs"
                      onClick={() => {
                        setConfirmReset(false);
                        reset();
                      }}
                    >
                      {t("review.delete_confirm_yes")}
                    </button>
                    <button
                      className="btn-secondary px-2 py-1 text-xs"
                      onClick={() => setConfirmReset(false)}
                    >
                      {t("review.delete_confirm_no")}
                    </button>
                  </div>
                ) : (
                  <button
                    className="btn-secondary self-start px-2 py-1 text-xs"
                    onClick={() => setConfirmReset(true)}
                  >
                    {t("review.reset")}
                  </button>
                )}
              </div>
            )}
            {leftovers.map((n) => (
              <div
                key={n}
                role="alert"
                className="mt-2 flex gap-2 items-center text-xs text-danger"
              >
                <span>{t("review.leftover", { n })}</span>
                <button
                  className="btn-secondary px-2 py-1 text-xs"
                  onClick={() => removeStep(n)}
                >
                  {t("review.leftover_retry")}
                </button>
              </div>
            ))}
          </div>

          <PipelineSelector />

          {/* Thumbnail strip */}
          <div className="px-4">
            {loading && (
              <p className="text-ink-muted text-xs">{t("review.loading")}</p>
            )}
            {error && <p className="text-danger text-xs">{error}</p>}
            {!loading && !error && (
              <>
                <p
                  className="text-ink-muted mb-1.5"
                  style={{ fontSize: "0.6875rem" }}
                >
                  {t("review.open_hint")}
                </p>
                <div
                  className="flex gap-2 overflow-x-auto pb-2"
                  style={{ scrollbarWidth: "thin" }}
                >
                  {thumbs.length > 0 && limboAfter(null)}
                  {thumbs.flatMap((thumb) => [
                    <ReviewThumb
                      key={thumb.path}
                      thumb={thumb}
                      natural={natural[thumb.step] ?? { w: 0, h: 0 }}
                      stored={stored[thumb.step] ?? []}
                      desired={desired[thumb.step] ?? []}
                      saveFailed={Boolean(failedSaves[thumb.step])}
                      onOpen={() => {
                        setOpenStep(thumb.step);
                        setConfirmDelete(false);
                      }}
                      onNatural={(size) =>
                        setNatural((n) => ({ ...n, [thumb.step]: size }))
                      }
                    />,
                    ...limboAfter(thumb.step),
                  ])}
                </div>
              </>
            )}
          </div>

          {markedCount > 0 && (
            <div className="px-4 pt-2 flex flex-col gap-1.5">
              <p
                className="text-ink-muted leading-snug"
                style={{ fontSize: "0.6875rem" }}
              >
                {t("review.marked_hint", { count: markedCount })}
              </p>
              <label className="flex items-center gap-2 text-xs">
                <input
                  type="checkbox"
                  checked={reviewed}
                  onChange={(e) => setReviewed(e.target.checked)}
                />
                {t("review.marked_confirm")}
              </label>
            </div>
          )}

          <p className="px-4 pt-2 text-xs text-ink-muted">
            {t("review.upload_notice")}
          </p>
        </div>

        {confirmDiscard && (
          <div role="alert" className="flex flex-col gap-1.5 px-4 pt-2 text-xs">
            <p>{t("review.discard_confirm")}</p>
            <div className="flex gap-2">
              <button
                className="btn-secondary px-2 py-1 text-xs"
                onClick={onCancel}
              >
                {t("review.delete_confirm_yes")}
              </button>
              <button
                className="btn-secondary px-2 py-1 text-xs"
                onClick={() => setConfirmDiscard(false)}
              >
                {t("review.delete_confirm_no")}
              </button>
            </div>
          </div>
        )}

        {/* Action buttons */}
        <div className="flex gap-2 px-4 pb-3 pt-2">
          {recording.kind === "file" && onLater && (
            <button
              onClick={onLater}
              className="btn-secondary flex-1 py-2 text-xs"
              // A save still running would fail unseen once the screen is gone.
              disabled={pending > 0}
              style={{
                opacity: pending > 0 ? 0.4 : 1,
                cursor: pending > 0 ? "not-allowed" : "pointer",
              }}
            >
              {t("review.later")}
            </button>
          )}
          <button
            onClick={
              recording.kind === "file"
                ? () => setConfirmDiscard(true)
                : onCancel
            }
            className="btn-secondary flex-1 py-2 text-xs"
          >
            {t("review.cancel")}
          </button>
          <button
            onClick={onConfirm}
            className="btn-primary flex-1 py-2 text-xs"
            disabled={blocked}
            style={{
              opacity: blocked ? 0.4 : 1,
              cursor: blocked ? "not-allowed" : "pointer",
            }}
          >
            {t("review.confirm")}
          </button>
        </div>
      </div>

      {open && (
        <StepEditor
          thumb={open}
          stored={stored[open.step] ?? []}
          desired={desired[open.step] ?? []}
          drawingDisabled={unreadable !== null}
          saving={pending > 0}
          saveError={failedSaves[open.step]}
          confirmDelete={confirmDelete}
          onAdd={(b) =>
            // A second identical box would share its React key and its removal.
            setStepBoxes(open.step, (list) =>
              hasBox(list, b) ? list : [...list, b],
            )
          }
          onRemove={(b) =>
            setStepBoxes(open.step, (list) =>
              list.filter((x) => boxKey(x) !== boxKey(b)),
            )
          }
          onRetrySave={() =>
            saveStep(open.step, desiredRef.current[open.step] ?? [])
          }
          onAskDelete={() => setConfirmDelete(true)}
          onCancelDelete={() => setConfirmDelete(false)}
          onDelete={() => {
            setConfirmDelete(false);
            removeStep(open.step);
          }}
          onClose={() => setOpenStep(null)}
        />
      )}
    </div>
  );
}
