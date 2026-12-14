import { beforeEach, describe, it, expect, vi } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { emit, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useRecorder } from "../hooks/useRecorder";
import { useWindowEvents } from "../hooks/useWindowEvents";
import { t } from "../i18n";
import { mockCommands } from "./mockCommands";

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
    expect(result.current.outputDir).toBeNull();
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

  it("is refused while another recording is under review", async () => {
    mockCommands({
      recording_steps: () => [],
      stop_recording: () => ({
        output_dir: "",
        failed_captures: 0,
        recording_id: OTHER,
      }),
    });
    const { result } = mainWindow();
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    await openFromAnotherWindow(ID);

    expect(result.current.recordingId).toBe(OTHER);
    refusedWith(ID, t("recordings.open_refused_reviewing"));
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
      answer([]);
      await Promise.all([first, second]);
    });

    expect(result.current.recordingId).toBe(OTHER);
    refusedWith(ID, t("recordings.open_refused_reviewing"));
  });
});
