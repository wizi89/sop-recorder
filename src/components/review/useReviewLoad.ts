import { useEffect, useRef, useState } from "react";
import {
  listCaptureRecords,
  listSessionScreenshots,
  loadRedactions,
  loadUnrecorded,
  readScreenshotBytes,
  type LoadedRedactions,
  type StepCaptureRecord,
} from "../../lib/tauri";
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
export function needsReview(record: StepCaptureRecord | undefined): boolean {
  if (!record) return true;
  return (
    record.password_check === "flagged" ||
    record.password_check === "unknown" ||
    record.capture_scope === "monitor_fallback" ||
    record.capture_scope === "unknown" ||
    record.window_list_partial
  );
}

/** Reads the recording once per `outputDir` and hands it to `onLoaded`. */
export function useReviewLoad(
  outputDir: string,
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
        // The records list every screenshot, so they are also the list of
        // paths. Only if they cannot be read is the folder listed on its own,
        // and then every step is marked: no record is never read as safe.
        let shots: Array<{
          step: number;
          path: string;
          record?: StepCaptureRecord;
        }>;
        try {
          shots = (await listCaptureRecords(outputDir)).map((record) => ({
            step: record.step,
            path: record.path,
            record,
          }));
        } catch {
          shots = await listSessionScreenshots(outputDir);
        }
        const loaded = await loadRedactions(outputDir);
        // Informational only: a file that cannot be read shows no limbos
        // rather than keeping the user from their steps.
        const unrecorded =
          (await loadUnrecorded(outputDir).catch(() => [])) ?? [];
        // Read each file's bytes and wrap in a Blob URL for display.
        const entries = await Promise.all(
          shots.map(async ({ step, path, record }) => {
            const bytes = await readScreenshotBytes(path);
            const blob = new Blob([bytes], { type: "image/png" });
            const url = URL.createObjectURL(blob);
            createdUrls.push(url);
            return { step, path, url, marked: needsReview(record) };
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
  }, [outputDir]);

  return { loading, error };
}
