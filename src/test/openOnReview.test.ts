import { beforeEach, describe, it, expect, vi } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useRecorder } from "../hooks/useRecorder";
import { useWindowEvents } from "../hooks/useWindowEvents";
import { t } from "../i18n";
import { commandsCalled, mockCommands } from "./mockCommands";

const ID = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
const OTHER = "7c1d2e3f-4a5b-4c6d-8e7f-9a0b1c2d3e4f";

// The main window as far as these events go: its recorder and its listeners.
function mainWindow() {
  return renderHook(() => {
    const recorder = useRecorder();
    useWindowEvents({
      onStop: recorder.stop,
      onCancel: recorder.cancel,
      openRecording: recorder.openRecording,
      closeDeleted: recorder.closeDeleted,
    });
    return recorder;
  });
}

/** Another window emits `recordings:open` with `id`. */
async function openFromAnotherWindow(id: string) {
  const calls = vi
    .mocked(listen)
    .mock.calls.filter((c) => c[0] === "recordings:open");
  const call = calls[calls.length - 1];
  if (!call) throw new Error("nobody listens to recordings:open");
  const handler = call[1] as (e: { payload: { id: string } }) => unknown;
  await act(async () => {
    await handler({ payload: { id } });
  });
}

/** Another window deleted the recording `id` (`recordings:deleted`). */
async function deletedInAnotherWindow(id: string) {
  const calls = vi
    .mocked(listen)
    .mock.calls.filter((c) => c[0] === "recordings:deleted");
  const call = calls[calls.length - 1];
  if (!call) throw new Error("nobody listens to recordings:deleted");
  const handler = call[1] as (e: { payload: { id: string } }) => unknown;
  await act(async () => {
    await handler({ payload: { id } });
  });
}

function refusedWith(id: string, reason: string) {
  expect(emit).toHaveBeenCalledWith("recordings:open_refused", { id, reason });
}

const show = vi.fn(() => Promise.resolve());
const setFocus = vi.fn(() => Promise.resolve());

describe("recordings:open, the open-on-review event", () => {
  beforeEach(() => {
    vi.mocked(getCurrentWindow).mockReturnValue({
      show,
      setFocus,
    } as unknown as ReturnType<typeof getCurrentWindow>);
  });

  it("opens the recording on the review screen when idle", async () => {
    mockCommands({ recording_steps: () => [] });
    const { result } = mainWindow();
    await openFromAnotherWindow(ID);

    expect(result.current.status).toBe("review");
    expect(result.current.recordingId).toBe(ID);
    expect(show).toHaveBeenCalled();
    expect(setFocus).toHaveBeenCalled();
    expect(emit).not.toHaveBeenCalledWith(
      "recordings:open_refused",
      expect.anything(),
    );
  });

  it("is refused while a recording runs", async () => {
    mockCommands({ recording_steps: () => [] });
    const { result } = mainWindow();
    await act(async () => {
      await result.current.start();
    });
    await openFromAnotherWindow(ID);

    expect(result.current.status).toBe("recording");
    expect(show).not.toHaveBeenCalled();
    refusedWith(ID, t("recordings.open_refused_recording"));
  });

  /** The main window shows OTHER on review, from a stopped recording. */
  async function reviewingOther(
    steps: (args?: Record<string, unknown>) => unknown = () => [],
  ) {
    mockCommands({
      recording_steps: steps,
      stop_recording: () => ({
        failed_captures: 0,
        recording_id: OTHER,
      }),
    });
    const view = mainWindow();
    await act(async () => {
      await view.result.current.start();
    });
    await act(async () => {
      await view.result.current.stop();
    });
    vi.mocked(invoke).mockClear();
    return view;
  }

  it("switches the review screen to the recording while another is under review", async () => {
    const { result } = await reviewingOther();
    await openFromAnotherWindow(ID);

    expect(result.current.status).toBe("review");
    expect(result.current.recordingId).toBe(ID);
    expect(show).toHaveBeenCalled();
    expect(emit).not.toHaveBeenCalledWith(
      "recordings:open_refused",
      expect.anything(),
    );
    // The hold moves to ID; nothing edits or deletes OTHER.
    const held = vi
      .mocked(invoke)
      .mock.calls.filter((c) => c[0] === "set_recording_under_review")
      .map((c) => (c[1] as { recordingId: string | null }).recordingId);
    expect(held).toEqual([ID]);
    const touchedOther = vi
      .mocked(invoke)
      .mock.calls.filter(
        (c) =>
          c[0] !== "recording_steps" &&
          JSON.stringify(c[1] ?? {}).includes(OTHER),
      );
    expect(touchedOther).toEqual([]);
  });

  it("keeps the recording on screen, and held, when the switch is refused", async () => {
    const { result } = await reviewingOther((args) => {
      if (args?.recordingId === ID) throw "newer app";
      return [];
    });
    await openFromAnotherWindow(ID);

    expect(result.current.status).toBe("review");
    expect(result.current.recordingId).toBe(OTHER);
    refusedWith(ID, "newer app");
    expect(invoke).toHaveBeenLastCalledWith("set_recording_under_review", {
      recordingId: OTHER,
    });
  });

  it("ignores Generate on the recording on screen while the switch reads the next one", async () => {
    let answer: (steps: never[]) => void = () => {};
    const { result } = await reviewingOther((args) =>
      args?.recordingId === ID
        ? new Promise((resolve) => {
            answer = resolve;
          })
        : [],
    );
    await act(async () => {
      const opening = openFromAnotherWindow(ID);
      await vi.waitFor(() =>
        expect(commandsCalled()).toContain("recording_steps"),
      );
      void result.current.confirmGeneration();
      answer([]);
      await opening;
    });

    expect(result.current.status).toBe("review");
    expect(result.current.recordingId).toBe(ID);
    expect(commandsCalled()).not.toContain("run_generation");
  });

  it("does nothing but show the window for the recording already on review", async () => {
    const { result } = await reviewingOther();
    await openFromAnotherWindow(OTHER);

    expect(result.current.recordingId).toBe(OTHER);
    expect(show).toHaveBeenCalled();
    expect(invoke).not.toHaveBeenCalledWith(
      "set_recording_under_review",
      expect.anything(),
    );
  });

  it("returns to the start screen when the recording on review was deleted", async () => {
    const { result } = await reviewingOther();
    await deletedInAnotherWindow(OTHER);

    expect(result.current.status).toBe("idle");
    expect(result.current.recordingId).toBeNull();
    expect(invoke).not.toHaveBeenCalledWith(
      "delete_recording",
      expect.anything(),
    );
  });

  it("stays on review when another recording was deleted", async () => {
    const { result } = await reviewingOther();
    await deletedInAnotherWindow(ID);

    expect(result.current.status).toBe("review");
    expect(result.current.recordingId).toBe(OTHER);
  });

  it("is refused while another recording is being sent", async () => {
    mockCommands({
      recording_steps: () => [],
      run_generation: () => new Promise(() => {}),
    });
    const { result } = mainWindow();
    await openFromAnotherWindow(OTHER);
    act(() => {
      void result.current.confirmGeneration();
    });
    await openFromAnotherWindow(ID);

    expect(result.current.status).toBe("processing");
    expect(result.current.recordingId).toBe(OTHER);
    refusedWith(ID, t("recordings.open_refused_sending"));
  });

  it("refuses a file from a newer app with the update message", async () => {
    const update =
      "Diese Aufnahme wurde mit einer neueren Version erstellt. Bitte aktualisiere die App.";
    mockCommands({
      recording_steps: () => {
        throw update;
      },
    });
    const { result } = mainWindow();
    await openFromAnotherWindow(ID);

    expect(result.current.status).toBe("idle");
    expect(result.current.recordingId).toBeNull();
    refusedWith(ID, update);
  });

  it("of two opens at once, only the first opens; the second is refused", async () => {
    let answer: (steps: never[]) => void = () => {};
    mockCommands({
      recording_steps: () =>
        new Promise((resolve) => {
          answer = resolve;
        }),
    });
    const { result } = mainWindow();
    const calls = vi
      .mocked(listen)
      .mock.calls.filter((c) => c[0] === "recordings:open");
    const handler = calls[calls.length - 1][1] as (e: {
      payload: { id: string };
    }) => Promise<void>;
    await act(async () => {
      const first = handler({ payload: { id: OTHER } });
      const second = handler({ payload: { id: ID } });
      await vi.waitFor(() =>
        expect(commandsCalled()).toContain("recording_steps"),
      );
      answer([]);
      await Promise.all([first, second]);
    });

    expect(result.current.recordingId).toBe(OTHER);
    refusedWith(ID, t("recordings.open_refused_opening"));
  });

  it("subscribes once, however often the main window re-renders", async () => {
    mockCommands({ recording_steps: () => [] });
    // App.tsx hands in callbacks that are new on every render.
    const { rerender } = renderHook(() => {
      const recorder = useRecorder();
      useWindowEvents({
        onStop: async () => recorder.stop(),
        onCancel: async () => recorder.cancel(),
        openRecording: (id) => recorder.openRecording(id),
        closeDeleted: (id) => recorder.closeDeleted(id),
      });
    });
    rerender();
    rerender();
    await openFromAnotherWindow(ID);

    const subscriptions = vi
      .mocked(listen)
      .mock.calls.filter((c) => c[0] === "recordings:open");
    expect(subscriptions).toHaveLength(1);
  });

  it("is refused while a recording is starting", async () => {
    let started: () => void = () => {};
    mockCommands({
      recording_steps: () => [],
      start_recording: () =>
        new Promise<void>((resolve) => {
          started = resolve;
        }),
    });
    const { result } = mainWindow();
    let starting: Promise<void> = Promise.resolve();
    act(() => {
      starting = result.current.start();
    });
    await openFromAnotherWindow(ID);
    await act(async () => {
      started();
      await starting;
    });

    expect(result.current.status).toBe("recording");
    expect(show).not.toHaveBeenCalled();
    refusedWith(ID, t("recordings.open_refused_recording"));
  });

  /** The main window shows `outcome` for OTHER, after its send. */
  async function outcomeFor(
    outcome: "done" | "error" | "pii_blocked" | "rate_limited",
  ) {
    mockCommands({
      recording_steps: () => [],
      run_generation: () => {
        if (outcome === "done") return "done";
        if (outcome === "rate_limited") throw '{"error":"rate_limit"}';
        throw "offline";
      },
    });
    const view = mainWindow();
    await openFromAnotherWindow(OTHER);
    await act(async () => {
      await view.result.current.confirmGeneration();
    });
    if (outcome === "pii_blocked")
      act(() => view.result.current.setPiiBlocked([{ kind: "email" }]));
    expect(view.result.current.status).toBe(outcome);
    vi.mocked(invoke).mockClear();
    vi.mocked(emit).mockClear();
    show.mockClear();
    return view;
  }

  it.each(["done", "error", "pii_blocked", "rate_limited"] as const)(
    "opens from the outcome %s and closes it",
    async (outcome) => {
      const { result } = await outcomeFor(outcome);
      await openFromAnotherWindow(ID);

      expect(result.current.status).toBe("review");
      expect(result.current.recordingId).toBe(ID);
      expect(result.current.error).toBeNull();
      expect(result.current.piiFindings).toBeNull();
      expect(result.current.rateLimit).toBeNull();
      expect(show).toHaveBeenCalled();
      expect(invoke).toHaveBeenCalledWith("recording_steps", {
        recordingId: ID,
      });
      expect(emit).not.toHaveBeenCalledWith(
        "recordings:open_refused",
        expect.anything(),
      );
    },
  );

  it("opens the recording whose send just failed", async () => {
    const { result } = await outcomeFor("error");
    await openFromAnotherWindow(OTHER);

    expect(result.current.status).toBe("review");
    expect(result.current.recordingId).toBe(OTHER);
    expect(result.current.error).toBeNull();
    expect(invoke).toHaveBeenCalledWith("recording_steps", {
      recordingId: OTHER,
    });
  });

  it("keeps the failed send's recording held when the open is refused", async () => {
    const { result } = await outcomeFor("error");
    mockCommands({
      recording_steps: () => {
        throw "newer app";
      },
    });
    await openFromAnotherWindow(ID);

    expect(result.current.status).toBe("error");
    expect(result.current.recordingId).toBe(OTHER);
    refusedWith(ID, "newer app");
    expect(invoke).toHaveBeenLastCalledWith("set_recording_under_review", {
      recordingId: OTHER,
    });
  });

  it("holds the id under review before it reads the file", async () => {
    mockCommands({ recording_steps: () => [] });
    mainWindow();
    await openFromAnotherWindow(ID);

    const order = vi
      .mocked(invoke)
      .mock.calls.map((c) => c[0])
      .filter(
        (c) => c === "set_recording_under_review" || c === "recording_steps",
      );
    expect(order.slice(0, 2)).toEqual([
      "set_recording_under_review",
      "recording_steps",
    ]);
    expect(invoke).toHaveBeenCalledWith("set_recording_under_review", {
      recordingId: ID,
    });
  });

  it("releases the id under review when the file is refused", async () => {
    mockCommands({
      recording_steps: () => {
        throw "newer app";
      },
    });
    mainWindow();
    await openFromAnotherWindow(ID);

    expect(invoke).toHaveBeenLastCalledWith("set_recording_under_review", {
      recordingId: null,
    });
  });
});
