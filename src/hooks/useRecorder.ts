import { useState, useCallback, useEffect, useRef } from "react";
import {
  startRecording,
  stopRecording,
  runGeneration,
  REDACTION_REFUSAL,
} from "../lib/tauri";
import {
  deleteRecording,
  recordingSteps,
  setRecordingUnderReview,
} from "../lib/recordingFile";
import { t } from "../i18n";
import {
  parseRateLimit,
  isReportable,
  type RateLimitInfo,
} from "../lib/serverErrors";

export type RecorderStatus =
  | "idle"
  | "recording"
  | "review"
  | "processing"
  | "done"
  | "error"
  | "pii_blocked"
  | "rate_limited";

interface RecorderState {
  status: RecorderStatus;
  statusMessage: string;
  /** The recording file on the review screen, or kept for a retry (ADR-0007). */
  recordingId: string | null;
  /// Captures that failed during the recording just stopped. Surfaced on the
  /// review screen so a recording that lost steps is never presented as whole.
  failedCaptures: number;
  error: string | null;
  /** The server job the failure belongs to, when the SSE stream named one.
   *  Carried so an error report can be joined to the server's own event for
   *  the same job (design D9's `job_id`); null for failures with no job. */
  errorJobId: string | null;
  piiFindings: unknown | null;
  rateLimit: RateLimitInfo | null;
  /** Why the last upload was refused because of the review screen's boxes
   *  (review-redaction D5). Such a refusal returns to the review screen, not
   *  the error screen, whose Retry would repeat it. */
  reviewError: string | null;
}

const IDLE: RecorderState = {
  status: "idle",
  statusMessage: "",
  recordingId: null,
  failedCaptures: 0,
  error: null,
  errorJobId: null,
  piiFindings: null,
  rateLimit: null,
  reviewError: null,
};

export function useRecorder() {
  const [state, setState] = useState<RecorderState>(IDLE);
  const generatingRef = useRef(false);
  // A stop or cancel sent while `startRecording` is pending would wait in Rust
  // and end the recording the moment it started, with no steps (#155).
  const startingRef = useRef(false);
  // Keep the latest recordingId in a ref so async actions can read it without
  // falling back into stale-closure bugs across act() boundaries in tests.
  const recordingIdRef = useRef<string | null>(null);
  useEffect(() => {
    recordingIdRef.current = state.recordingId;
  }, [state.recordingId]);

  const statusRef = useRef<RecorderStatus>("idle");
  statusRef.current = state.status;
  const openingRef = useRef(false);

  // The backend refuses to delete the recording file this window holds
  // (review, sending, a failed send to retry). Sent only on a change.
  const underReview = state.status !== "idle" ? state.recordingId : null;
  const underReviewSent = useRef<string | null>(null);
  useEffect(() => {
    if (underReview === underReviewSent.current) return;
    underReviewSent.current = underReview;
    void setRecordingUnderReview(underReview).catch(() => {});
  }, [underReview]);

  const start = useCallback(async () => {
    startingRef.current = true;
    try {
      await startRecording();
      setState({
        status: "recording",
        statusMessage: "",
        recordingId: null,
        failedCaptures: 0,
        error: null,
        errorJobId: null,
        piiFindings: null,
        rateLimit: null,
        reviewError: null,
      });
    } catch (e) {
      setState({
        status: "error",
        statusMessage: "",
        recordingId: null,
        failedCaptures: 0,
        error: String(e),
        errorJobId: null,
        piiFindings: null,
        rateLimit: null,
        reviewError: null,
      });
    } finally {
      startingRef.current = false;
    }
  }, []);

  /**
   * Stop the recording and transition to `review` so the user can
   * inspect captured screenshots before committing to a generation.
   * Does NOT invoke `runGeneration` -- that only happens when the user
   * confirms from the review screen via `confirmGeneration`.
   *
   * While `stopRecording` runs on the Rust side (which now waits for any
   * in-flight screenshot captures to finish writing) we transition to
   * `processing` + `stopping` status so the compact bar disappears and the
   * user sees a full-size "Aufnahme wird verarbeitet..." message. Only
   * after Rust returns do we flip to `review` with a stable filesystem.
   *
   * If zero screenshots were captured we skip review and go straight back
   * to idle with a `no_clicks` hint, matching the legacy behavior.
   */
  const stop = useCallback(async () => {
    if (generatingRef.current || startingRef.current) return;
    // Immediately show the localized "stopping" message so the user gets
    // feedback while the Rust side waits for in-flight captures. Uses the
    // already-translated string directly (no sentinel + mapping dance) so
    // there is no window where a raw English identifier can leak to the UI.
    setState((s) => ({
      ...s,
      status: "processing" as const,
      statusMessage: t("status.stopping"),
      error: null,
      errorJobId: null,
      piiFindings: null,
      rateLimit: null,
    }));
    try {
      const { failed_captures: failedCaptures, recording_id: recordingId } =
        await stopRecording();
      setState((s) => ({
        ...s,
        status: "review",
        recordingId,
        failedCaptures,
        reviewError: null,
        statusMessage: "",
        error: null,
        errorJobId: null,
        piiFindings: null,
        rateLimit: null,
      }));
    } catch (e) {
      const msg = String(e);
      setState((s) => {
        if (s.status === "pii_blocked") return s;
        if (msg.includes("No screenshots found")) {
          return {
            ...s,
            status: "idle" as const,
            error: null,
            statusMessage: "no_clicks",
          };
        }
        return { ...s, status: "error" as const, error: msg, errorJobId: null };
      });
    }
  }, []);

  // Shared generation runner: invoke the pipeline against the recording file
  // `recordingId` and walk the post-generation state machine
  // (done / error / pii_blocked / rate_limited).
  const runAgainst = useCallback(async (recordingId: string) => {
    // While `openRecording` reads the next recording, the one on screen is
    // about to be replaced: no Generate for it.
    if (generatingRef.current || openingRef.current) return;
    recordingIdRef.current = recordingId;
    setState((s) => ({
      ...s,
      recordingId,
      status: "processing" as const,
      statusMessage: "",
      error: null,
      reviewError: null,
    }));
    generatingRef.current = true;
    try {
      const outcome = await runGeneration(recordingId);
      if (outcome === "handed_off") {
        // The guide is saved into its guide folder when the job ends; the
        // user goes on now. Nothing is kept for retry: it is on the server.
        setState((s) => ({
          ...s,
          status: "idle" as const,
          recordingId: null,
          statusMessage: "handed_off",
        }));
        return;
      }
      setState((s) => ({ ...s, status: "done" as const, statusMessage: "" }));
    } catch (e) {
      const msg = String(e);
      setState((s) => {
        if (s.status === "pii_blocked") return s;
        const refused = msg.indexOf(REDACTION_REFUSAL);
        if (refused >= 0) {
          return {
            ...s,
            status: "review" as const,
            error: null,
            reviewError: msg.slice(refused + REDACTION_REFUSAL.length),
          };
        }
        const rl = parseRateLimit(msg);
        if (rl) {
          return {
            ...s,
            status: "rate_limited" as const,
            error: null,
            rateLimit: rl,
          };
        }
        return {
          ...s,
          status: "error" as const,
          error: msg,
          errorJobId: null,
        };
      });
    } finally {
      generatingRef.current = false;
    }
  }, []);

  /**
   * Confirm from the review screen, or Retry after a failed send: generate
   * from the recording file. Reads the id via a ref rather than via closure
   * so the latest value is visible even across the async boundary.
   */
  const confirmGeneration = useCallback(async () => {
    const recordingId = recordingIdRef.current;
    if (recordingId) await runAgainst(recordingId);
  }, [runAgainst]);

  /**
   * "Verwerfen" on the review screen: the recording file is deleted for good
   * and the app returns to idle.
   */
  const cancelFromReview = useCallback(() => {
    const id = recordingIdRef.current;
    if (id) {
      // Cleared first, or the backend refuses the user's own discard. A
      // refused or failed deletion keeps the file: say so rather than let
      // the user believe it is gone.
      underReviewSent.current = null;
      void setRecordingUnderReview(null)
        .then(() => deleteRecording(id))
        .catch((e) =>
          setState((s) =>
            s.status === "idle"
              ? { ...s, status: "error", error: String(e) }
              : s,
          ),
        );
    }
    setState({
      status: "idle",
      statusMessage: "",
      recordingId: null,
      failedCaptures: 0,
      error: null,
      errorJobId: null,
      piiFindings: null,
      rateLimit: null,
      reviewError: null,
    });
  }, []);

  /**
   * "Später" on the review screen: back to idle without discarding or
   * sending. The recording file stays an unfinished recording; going idle
   * clears the id under review through the effect above.
   */
  const laterFromReview = useCallback(() => {
    setState({
      status: "idle",
      statusMessage: "",
      recordingId: null,
      failedCaptures: 0,
      error: null,
      errorJobId: null,
      piiFindings: null,
      rateLimit: null,
      reviewError: null,
    });
  }, []);

  /**
   * Open a recording file on the review screen, for another window's
   * `recordings:open`. From idle; from review, where it replaces the
   * recording on screen, whose edits are already on disk; or from an outcome
   * (done, error, pii_blocked, rate_limited), which it closes; its recording
   * stays on the recordings screen. Resolves to why not while a recording
   * runs, a send runs or another open runs. A file from a newer app, one
   * still recorded or one whose job runs is refused with `recording_steps`'
   * own message.
   */
  const openRecording = useCallback(
    async (id: string): Promise<string | null> => {
      const busy = statusRef.current;
      // A recording starting, or being stopped (processing, no id yet).
      if (
        busy === "recording" ||
        startingRef.current ||
        (busy === "processing" && !recordingIdRef.current)
      )
        return t("recordings.open_refused_recording");
      if (busy === "processing") return t("recordings.open_refused_sending");
      // Taken before the await, so a second open meanwhile is refused.
      if (openingRef.current) return t("recordings.open_refused_opening");
      // An outcome holds its recording too: a refused open holds it again.
      // Only review short-circuits the recording already on screen.
      const prev = busy === "idle" ? null : recordingIdRef.current;
      if (busy === "review" && id === prev) return null;
      openingRef.current = true;
      // Held before the file is read, so no other window deletes it between
      // the read and the review screen. A refusal holds the previous one again.
      underReviewSent.current = id;
      try {
        await setRecordingUnderReview(id);
        await recordingSteps(id);
      } catch (e) {
        underReviewSent.current = prev;
        void setRecordingUnderReview(prev).catch(() => {});
        return String(e);
      } finally {
        openingRef.current = false;
      }
      statusRef.current = "review";
      recordingIdRef.current = id;
      setState({ ...IDLE, status: "review", recordingId: id });
      return null;
    },
    [],
  );

  /**
   * The recording `id` was deleted (`recordings:deleted`): if this window
   * holds it (review, or a failed send to retry), back to the start screen.
   * Nothing to delete here. The backend refuses a deletion while it is sent.
   */
  const closeDeleted = useCallback((id: string) => {
    const busy = statusRef.current;
    if (busy === "idle" || busy === "recording" || busy === "processing")
      return;
    if (recordingIdRef.current !== id) return;
    // The backend already released it.
    underReviewSent.current = null;
    statusRef.current = "idle";
    recordingIdRef.current = null;
    setState(IDLE);
  }, []);

  /**
   * "Abbrechen" on the recording bar: the bar says the recording is
   * discarded, so its recording file is deleted for good, as "Verwerfen"
   * does. A failed deletion keeps the file: say so rather than let the user
   * believe it is gone.
   */
  const cancel = useCallback(async () => {
    if (startingRef.current) return;
    let deleted: Promise<void> = Promise.resolve();
    try {
      const stopped = await stopRecording();
      deleted = deleteRecording(stopped.recording_id);
    } catch {
      // Nothing was recording, or the stop failed: nothing to delete.
    }
    void deleted.catch((e) =>
      setState((s) =>
        s.status === "idle" ? { ...s, status: "error", error: String(e) } : s,
      ),
    );
    setState({
      status: "idle",
      statusMessage: "",
      recordingId: null,
      failedCaptures: 0,
      error: null,
      errorJobId: null,
      piiFindings: null,
      rateLimit: null,
      reviewError: null,
    });
  }, []);

  const reset = useCallback(() => {
    setState({
      status: "idle",
      statusMessage: "",
      recordingId: null,
      failedCaptures: 0,
      error: null,
      errorJobId: null,
      piiFindings: null,
      rateLimit: null,
      reviewError: null,
    });
  }, []);

  const setStatusMessage = useCallback((msg: string) => {
    setState((s) => ({ ...s, statusMessage: msg }));
  }, []);

  const setProcessing = useCallback(() => {
    setState((s) => ({
      ...s,
      status: "processing" as const,
      error: null,
      statusMessage: "",
    }));
  }, []);

  const setError = useCallback((msg: string, jobId?: string | null) => {
    // Route rate-limit errors to the structured modal even when they arrive
    // via the SSE `error` event path instead of the thrown-error path.
    const rl = parseRateLimit(msg);
    if (rl) {
      setState((s) => ({
        ...s,
        status: "rate_limited" as const,
        error: null,
        rateLimit: rl,
      }));
      return;
    }
    setState((s) => ({
      ...s,
      status: "error" as const,
      error: msg,
      errorJobId: jobId ?? null,
    }));
  }, []);

  const setPiiBlocked = useCallback((findings: unknown) => {
    setState((s) => ({
      ...s,
      status: "pii_blocked" as const,
      piiFindings: findings,
    }));
  }, []);

  /**
   * Put the recorder directly into the rate-limited state with explicit
   * count/limit numbers. Used to block a recording attempt BEFORE any capture
   * happens when we already know the user is at quota.
   */
  const setRateLimited = useCallback((count: number, limit: number) => {
    setState((s) => ({
      ...s,
      status: "rate_limited" as const,
      error: null,
      rateLimit: { count, limit },
    }));
  }, []);

  /**
   * Dismiss the rate-limit modal while keeping the recording id, so the user
   * can still retry after topping up quota. Transitions to idle and clears
   * rateLimit.
   */
  const dismissRateLimit = useCallback(() => {
    setState((s) => ({
      ...s,
      status: "idle" as const,
      error: null,
      rateLimit: null,
      // deliberately keep recordingId so Retry can reuse it
    }));
  }, []);

  /**
   * The current error, when it is one worth offering a report for (design
   * D6). Null for every outcome the product presents as normal -- the quota,
   * a PII block, a recording with no clicks, an expired session, a stop with
   * nothing running, a cancelled dialog -- so the offer never appears on a
   * screen that is already explaining itself.
   *
   * The exclusion list itself lives in `lib/serverErrors.ts`, beside
   * `parseRateLimit`, which is one of the exclusions and which this reuses;
   * that keeps the whole list testable without rendering a hook.
   */
  const reportableError =
    state.status === "error" && state.error && isReportable(state.error)
      ? state.error
      : null;

  return {
    ...state,
    reportableError,
    /** The job id to attach to a report for `reportableError`, if any. */
    reportableJobId: reportableError ? state.errorJobId : null,
    start,
    stop,
    confirmGeneration,
    cancelFromReview,
    laterFromReview,
    openRecording,
    closeDeleted,
    cancel,
    reset,
    setStatusMessage,
    setProcessing,
    setError,
    setPiiBlocked,
    setRateLimited,
    dismissRateLimit,
  };
}
