import { useCallback, useEffect } from "react";
import { emit, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { deleteLastScreenshot } from "../lib/tauri";
import { safeUnlisten } from "../lib/safeUnlisten";

interface WindowEventActions {
  onStop: () => Promise<void>;
  onCancel: () => Promise<void>;
  /** Resolves to why the recording was not opened, or null. */
  openRecording: (id: string) => Promise<string | null>;
}

/**
 * The events other windows send the main window.
 *
 * The bar's three controls: the bar deliberately holds no recording state: it
 * emits, and this window -- hidden but still running -- performs the same
 * actions it always did. One owner of the recorder means the two webviews
 * cannot disagree about what is happening, and the bar stays a remote control
 * rather than a second brain.
 *
 * `recordings:open`: any window (the recordings screen) asks to open a
 * recording file on this window's review screen. Refused while this window
 * is busy; `recordings:open_refused` says why.
 */
export function useWindowEvents({
  onStop,
  onCancel,
  openRecording,
}: WindowEventActions) {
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
      listen("bar:stop", () => void onStop()),
      listen("bar:cancel", () => void onCancel()),
      listen("bar:undo", () => void undoLastScreenshot()),
      listen<{ id: string }>("recordings:open", async ({ payload }) => {
        const reason = await openRecording(payload.id);
        if (reason) {
          await emit("recordings:open_refused", { id: payload.id, reason });
          return;
        }
        const main = getCurrentWindow();
        await main.show();
        await main.setFocus();
      }),
    ]);
    return () => {
      void unlisten.then((fns) => fns.forEach(safeUnlisten));
    };
  }, [onStop, onCancel, openRecording, undoLastScreenshot]);
}
