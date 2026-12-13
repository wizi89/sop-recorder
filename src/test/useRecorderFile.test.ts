import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { useRecorder } from "../hooks/useRecorder";

const mockInvoke = vi.mocked(invoke);

// A recording into its recording file (ADR-0007), from Stop to the review
// screen's actions.
describe("useRecorder on a recording file", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("a recording into its recording file opens the review screen on that file at Stop", async () => {
    const id = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    mockInvoke
      .mockResolvedValueOnce(undefined) // start_recording
      .mockResolvedValueOnce({
        output_dir: "C:\\out\\SOP never created",
        failed_captures: 2,
        recording_id: id,
      });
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
    mockInvoke
      .mockResolvedValueOnce(undefined) // start_recording
      .mockResolvedValueOnce({
        output_dir: "C:\\out\\SOP never created",
        failed_captures: 0,
        recording_id: id,
      })
      .mockRejectedValueOnce("Die Aufnahme läuft noch."); // delete_recording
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
    mockInvoke
      .mockResolvedValueOnce(undefined) // start_recording
      .mockResolvedValueOnce({
        output_dir: "C:\\out\\SOP never created",
        failed_captures: 0,
        recording_id: id,
      })
      .mockResolvedValueOnce(undefined); // delete_recording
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
    mockInvoke
      .mockResolvedValueOnce(undefined) // start_recording
      .mockResolvedValueOnce({
        output_dir: "C:\\out\\SOP never created",
        failed_captures: 0,
        recording_id: id,
      })
      .mockResolvedValueOnce("handed_off"); // run_generation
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
    mockInvoke
      .mockResolvedValueOnce(undefined) // start_recording
      .mockResolvedValueOnce({
        output_dir: "C:\\out\\SOP never created",
        failed_captures: 0,
        recording_id: id,
      })
      .mockRejectedValueOnce("[redaction] Schwärzungen nicht lesbar.");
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
});
