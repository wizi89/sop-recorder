import { useCallback, useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { deleteLastScreenshot } from "../lib/tauri";
import { safeUnlisten } from "../lib/safeUnlisten";

interface WindowEventActions {
  stop: () => Promise<void>;
  cancel: () => Promise<void>;
}

/**
 * The events other windows send the main window.
 *
 * The bar's three controls: the bar deliberately holds no recording state: it
 * emits, and this window -- hidden but still running -- performs the same
 * actions it always did. One owner of the recorder means the two webviews
 * cannot disagree about what is happening, and the bar stays a remote control
 * rather than a second brain.
 */
export function useWindowEvents({ stop, cancel }: WindowEventActions) {
  const undoLastScreenshot = useCallback(async () => {
    try {
      // Rust side decrements the counter; the useCaptureCount hook reflects
      // the new value on the next step_captured event.
      await deleteLastScreenshot();
    } catch (e) {
      console.warn("Undo failed:", e);
    }
  }, []);

  useEffect(() => {
    const unlisten = Promise.all([
      listen("bar:stop", () => void stop()),
      listen("bar:cancel", () => void cancel()),
      listen("bar:undo", () => void undoLastScreenshot()),
    ]);
    return () => {
      void unlisten.then((fns) => fns.forEach(safeUnlisten));
    };
  }, [stop, cancel, undoLastScreenshot]);
}
