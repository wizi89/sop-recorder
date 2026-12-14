import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { useRecorder } from "../hooks/useRecorder";
import { commandsCalled, mockCommands } from "./mockCommands";

const mockInvoke = vi.mocked(invoke);

/** Stop ends a recording into the recording file `id`. */
function stopsInto(id: string, failedCaptures = 0) {
  return {
    stop_recording: () => ({
      output_dir: "C:\\out\\SOP never created",
      failed_captures: failedCaptures,
      recording_id: id,
    }),
  };
}

// A recording into its recording file (ADR-0007), from Stop to the review
// screen's actions.
describe("useRecorder on a recording file", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("a recording into its recording file opens the review screen on that file at Stop", async () => {
    const id = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    mockCommands(stopsInto(id, 2));
    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });

    expect(result.current.status).toBe("review");
    expect(result.current.recordingId).toBe(id);
    // The folder was never created; nothing may point at it.
    expect(result.current.outputDir).toBeNull();
    expect(result.current.failedCaptures).toBe(2);
    expect(result.current.statusMessage).toBe("");
  });

  it("a refused deletion of a recording file is shown, not swallowed", async () => {
    const id = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    mockCommands({
      ...stopsInto(id),
      delete_recording: () => {
        throw "Die Aufnahme läuft noch.";
      },
    });
    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    await act(async () => {
      result.current.cancelFromReview();
    });

    expect(result.current.status).toBe("error");
    expect(result.current.error).toBe("Die Aufnahme läuft noch.");
  });

  it("Verwerfen on a recording file deletes the file", async () => {
    const id = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    mockCommands(stopsInto(id));
    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    await act(async () => {
      result.current.cancelFromReview();
    });

    expect(result.current.status).toBe("idle");
    expect(result.current.recordingId).toBeNull();
    expect(mockInvoke).toHaveBeenCalledWith("delete_recording", {
      recordingId: id,
    });
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "discard_recording",
      expect.anything(),
    );
  });

  it("confirming a recording file generates from that file", async () => {
    const id = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    mockCommands({ ...stopsInto(id), run_generation: () => "handed_off" });
    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    await act(async () => {
      await result.current.confirmGeneration();
    });

    expect(mockInvoke).toHaveBeenCalledWith("run_generation", {
      outputDir: null,
      recordingId: id,
    });
    expect(result.current.status).toBe("idle");
    expect(result.current.statusMessage).toBe("handed_off");
    expect(result.current.recordingId).toBeNull();
  });

  it("a refused upload of a recording file returns to its review screen", async () => {
    const id = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    mockCommands({
      ...stopsInto(id),
      run_generation: () => {
        throw "[redaction] Schwärzungen nicht lesbar.";
      },
    });
    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    await act(async () => {
      await result.current.confirmGeneration();
    });

    expect(result.current.status).toBe("review");
    expect(result.current.recordingId).toBe(id);
    expect(result.current.reviewError).toBe("Schwärzungen nicht lesbar.");
  });

  it("the review screen on a recording file sets the id under review, and handing it off clears it", async () => {
    const id = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    mockCommands({ ...stopsInto(id), run_generation: () => "handed_off" });
    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    expect(mockInvoke).toHaveBeenCalledWith("set_recording_under_review", {
      recordingId: id,
    });

    await act(async () => {
      await result.current.confirmGeneration();
    });
    expect(mockInvoke).toHaveBeenLastCalledWith("set_recording_under_review", {
      recordingId: null,
    });
  });

  it("Verwerfen clears the id under review before it deletes the file", async () => {
    const id = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    mockCommands(stopsInto(id));
    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    await act(async () => {
      result.current.cancelFromReview();
    });

    const calls = vi.mocked(invoke).mock.calls;
    const cleared = calls.findIndex(
      ([cmd, args]) =>
        cmd === "set_recording_under_review" &&
        (args as { recordingId: string | null }).recordingId === null,
    );
    expect(cleared).toBeGreaterThanOrEqual(0);
    expect(commandsCalled().indexOf("delete_recording")).toBeGreaterThan(
      cleared,
    );
  });

  it("Später keeps the file and clears the id under review", async () => {
    const id = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    mockCommands(stopsInto(id));
    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    await act(async () => {
      result.current.laterFromReview();
    });

    expect(result.current.status).toBe("idle");
    expect(result.current.recordingId).toBeNull();
    expect(mockInvoke).toHaveBeenLastCalledWith("set_recording_under_review", {
      recordingId: null,
    });
    const called = commandsCalled();
    expect(called).not.toContain("delete_recording");
    expect(called).not.toContain("discard_recording");
    expect(called).not.toContain("run_generation");
  });

  it("a recording folder never sets an id under review", async () => {
    mockCommands({
      stop_recording: () => ({
        output_dir: "C:\\out\\SOP",
        failed_captures: 0,
        recording_id: null,
      }),
    });
    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    await act(async () => {
      result.current.cancelFromReview();
    });
    expect(commandsCalled()).not.toContain("set_recording_under_review");
  });

  it("dismissing the quota notice after a send of a recording file clears the id under review", async () => {
    const id = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    mockCommands({
      ...stopsInto(id),
      run_generation: () => {
        throw "Generation limit reached (5/5)";
      },
    });
    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    await act(async () => {
      await result.current.confirmGeneration();
    });
    expect(result.current.status).toBe("rate_limited");
    act(() => {
      result.current.dismissRateLimit();
    });

    expect(mockInvoke).toHaveBeenLastCalledWith("set_recording_under_review", {
      recordingId: null,
    });
  });
});
