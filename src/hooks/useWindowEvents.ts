import { useEffect, useRef } from "react";
import { emit, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { deleteLastScreenshot } from "../lib/tauri";
import { safeUnlisten } from "../lib/safeUnlisten";

interface WindowEventActions {
  onStop: () => Promise<void>;
  onCancel: () => Promise<void>;
  /** Resolves to why the recording was not opened, or null. */
  openRecording: (id: string) => Promise<string | null>;
  /** The recording `id` was deleted, by any window. */
  closeDeleted: (id: string) => void;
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
 *
 * `recordings:deleted`: the backend deleted a recording file; if it is the one
 * on this window's review screen, the window returns to the start screen.
 */
export function useWindowEvents(actions: WindowEventActions) {
  // The latest callbacks, so the listeners subscribe once: the caller's
  // callbacks change on every render, and re-subscribing each time left a
  // moment where the old and the new listener both ran an event.
  const latest = useRef(actions);
  latest.current = actions;

  useEffect(() => {
    let cancelled = false;
    let fns: UnlistenFn[] = [];
    void Promise.all([
      listen("bar:stop", () => void latest.current.onStop()),
      listen("bar:cancel", () => void latest.current.onCancel()),
      listen("bar:undo", () => void undoLastScreenshot()),
      listen<{ id: string }>("recordings:open", async ({ payload }) => {
        const reason = await latest.current.openRecording(payload.id);
        if (reason) {
          await emit("recordings:open_refused", { id: payload.id, reason });
          return;
        }
        const main = getCurrentWindow();
        await main.show();
        await main.setFocus();
      }),
      listen<{ id: string }>("recordings:deleted", ({ payload }) =>
        latest.current.closeDeleted(payload.id),
      ),
    ]).then((subscribed) => {
      if (cancelled) subscribed.forEach(safeUnlisten);
      else fns = subscribed;
    });
    return () => {
      cancelled = true;
      fns.forEach(safeUnlisten);
    };
  }, []);
}

async function undoLastScreenshot() {
  try {
    // Rust side decrements the counter; the useCaptureCount hook reflects
    // the new value on the next step_captured event.
    await deleteLastScreenshot();
  } catch (e) {
    console.warn("Undo failed:", e);
  }
}
