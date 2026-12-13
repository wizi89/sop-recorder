import { useEffect, useRef, useState } from "react";
import type { LoadedRedactions } from "../../lib/tauri";
import type { RecordingStep } from "../../lib/recordingFile";
import type { ReviewSource } from "./reviewSource";
import type { UnrecordedVisit } from "../../lib/limbos";
import type { Thumb } from "../StepEditor";

/** What the review screen opens with. */
export interface ReviewLoad {
  thumbs: Thumb[];
  /** When each step was taken, to place the limbos between them. */
  times: Record<number, number>;
  visits: UnrecordedVisit[];
  loaded: LoadedRedactions;
}

/**
 * A step the user has to look at before generating (privacy-capture D7): the
 * password check may have missed a field, the active window could not be
 * determined, the window list was partial (masking on or off), or the step
 * carries no record of how it was captured.
 */
export function needsReview(record: RecordingStep | undefined): boolean {
  if (!record) return true;
  return (
    record.password_check === "flagged" ||
    record.password_check === "unknown" ||
    record.capture_scope === "monitor_fallback" ||
    record.capture_scope === "unknown" ||
    record.window_list_partial
  );
}

/**
 * Reads the recording once per `recordingKey` and hands it to `onLoaded`.
 * `source` must be the source of that recording.
 */
export function useReviewLoad(
  source: ReviewSource,
  recordingKey: string,
  onLoaded: (load: ReviewLoad) => void,
) {
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const onLoadedRef = useRef(onLoaded);
  onLoadedRef.current = onLoaded;

  useEffect(() => {
    let cancelled = false;
    const createdUrls: string[] = [];

    (async () => {
      try {
        const shots = await source.shots();
        const loaded = await source.boxes();
        // Informational only: a file that cannot be read shows no limbos
        // rather than keeping the user from their steps.
        const unrecorded = (await source.unrecorded().catch(() => [])) ?? [];
        // Read each file's bytes and wrap in a Blob URL for display.
        const entries = await Promise.all(
          shots.map(async (shot) => {
            const { step, key, record } = shot;
            const bytes = await source.screenshot(shot);
            const blob = new Blob([bytes], { type: "image/png" });
            const url = URL.createObjectURL(blob);
            createdUrls.push(url);
            return { step, path: key, url, marked: needsReview(record) };
          }),
        );
        if (cancelled) {
          createdUrls.forEach((u) => URL.revokeObjectURL(u));
          return;
        }
        onLoadedRef.current({
          thumbs: entries,
          times: Object.fromEntries(
            shots.map((x) => [x.step, x.record?.timestamp_seconds ?? 0]),
          ),
          visits: unrecorded,
          loaded,
        });
        setLoading(false);
      } catch (e) {
        if (cancelled) return;
        setError(String(e));
        setLoading(false);
      }
    })();

    return () => {
      cancelled = true;
      // Revoke blob URLs to free memory on unmount.
      createdUrls.forEach((u) => URL.revokeObjectURL(u));
    };
    // `source` is rebuilt every render; the recording it reads is the key.
    // biome-ignore lint/correctness/useExhaustiveDependencies: see above
  }, [recordingKey]);

  return { loading, error };
}
