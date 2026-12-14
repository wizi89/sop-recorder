import { useEffect, useRef } from "react";
import { catchUpJobs } from "../lib/tauri";

/**
 * Once per start, as soon as the app is signed in (so a token exists), starts
 * the catch-up of jobs handed off before the app was closed; that runs in the
 * background. An unfinished recording is not asked about: the start screen's
 * hint leads to the Aufnahmen page.
 */
export function useCatchUp(ready: boolean) {
  const started = useRef(false);
  useEffect(() => {
    if (!ready || started.current) return;
    started.current = true;
    void catchUpJobs().catch(() => {});
  }, [ready]);
}
