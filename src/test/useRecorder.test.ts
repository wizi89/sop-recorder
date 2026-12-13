import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { useRecorder } from "../hooks/useRecorder";

const mockInvoke = vi.mocked(invoke);

describe("useRecorder", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("starts in idle state", () => {
    const { result } = renderHook(() => useRecorder());
    expect(result.current.status).toBe("idle");
    expect(result.current.outputDir).toBeNull();
    expect(result.current.error).toBeNull();
    expect(result.current.statusMessage).toBe("");
    expect(result.current.reviewError).toBeNull();
  });

  it("transitions to recording on start", async () => {
    mockInvoke.mockResolvedValueOnce(undefined);
    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      await result.current.start();
    });

    expect(result.current.status).toBe("recording");
    expect(mockInvoke).toHaveBeenCalledWith("start_recording");
  });

  it("ignores stop and cancel while the start is still pending", async () => {
    // A slow microphone keeps start_recording pending for seconds; a stop
    // sent then ended the recording the moment it started (#155).
    let finishStart: () => void = () => {};
    mockInvoke.mockImplementation((cmd: string) =>
      cmd === "start_recording"
        ? new Promise<void>((resolve) => {
            finishStart = resolve;
          })
        : Promise.resolve({ output_dir: "x", failed_captures: 0 }),
    );
    const { result } = renderHook(() => useRecorder());

    let started: Promise<void> = Promise.resolve();
    act(() => {
      started = result.current.start();
    });
    await act(async () => {
      await result.current.stop();
      await result.current.cancel();
    });
    expect(mockInvoke).not.toHaveBeenCalledWith("stop_recording");

    await act(async () => {
      finishStart();
      await started;
    });
    expect(result.current.status).toBe("recording");
  });

  it("stop transitions to review, then confirmGeneration completes to done", async () => {
    const outputDir = "C:\\Users\\test\\output";
    const stopped = { output_dir: outputDir, failed_captures: 0 };
    mockInvoke
      .mockResolvedValueOnce(undefined) // start_recording
      .mockResolvedValueOnce(stopped) // stop_recording
      .mockResolvedValueOnce(undefined); // run_generation

    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      await result.current.start();
    });

    await act(async () => {
      await result.current.stop();
    });

    // Stop now transitions to review, NOT directly to processing/done
    expect(result.current.status).toBe("review");
    expect(result.current.outputDir).toBe(outputDir);

    await act(async () => {
      await result.current.confirmGeneration();
    });

    expect(result.current.status).toBe("done");
    expect(result.current.outputDir).toBe(outputDir);
    expect(result.current.statusMessage).toBe("");
    expect(mockInvoke).toHaveBeenCalledWith("stop_recording");
    expect(mockInvoke).toHaveBeenCalledWith("run_generation", {
      outputDir,
    });
  });

  it("a handed-off generation returns to idle at once, ready for the next recording", async () => {
    const outputDir = "C:\\Users\\test\\output";
    mockInvoke
      .mockResolvedValueOnce(undefined) // start_recording
      .mockResolvedValueOnce({ output_dir: outputDir, failed_captures: 0 })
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

    expect(result.current.status).toBe("idle");
    expect(result.current.statusMessage).toBe("handed_off");
    // Nothing to retry from: the recording is on the server.
    expect(result.current.outputDir).toBeNull();

    mockInvoke.mockResolvedValueOnce(undefined); // start_recording
    await act(async () => {
      await result.current.start();
    });
    expect(result.current.status).toBe("recording");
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

  it("cancelFromReview discards session and returns to idle", async () => {
    const outputDir = "C:\\Users\\test\\output";
    const stopped = { output_dir: outputDir, failed_captures: 0 };
    mockInvoke
      .mockResolvedValueOnce(undefined) // start_recording
      .mockResolvedValueOnce(stopped); // stop_recording

    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    expect(result.current.status).toBe("review");

    await act(async () => {
      result.current.cancelFromReview();
    });

    expect(result.current.status).toBe("idle");
    expect(result.current.outputDir).toBeNull();
    // run_generation was NOT called
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "run_generation",
      expect.anything(),
    );
    // and the recording is not offered again at the next start
    expect(mockInvoke).toHaveBeenCalledWith("discard_recording", { outputDir });
  });

  it("a recording cancelled while running is not offered at the next start", async () => {
    const outputDir = "C:\Users\test\output";
    mockInvoke
      .mockResolvedValueOnce(undefined) // start_recording
      .mockResolvedValueOnce({ output_dir: outputDir, failed_captures: 0 }); // stop_recording

    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.cancel();
    });

    expect(result.current.status).toBe("idle");
    expect(mockInvoke).toHaveBeenCalledWith("discard_recording", { outputDir });
  });

  it("transitions to error on start failure", async () => {
    mockInvoke.mockRejectedValueOnce(new Error("No mic"));
    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      await result.current.start();
    });

    expect(result.current.status).toBe("error");
    expect(result.current.error).toContain("No mic");
  });

  it("transitions to error on generation failure after review confirm", async () => {
    mockInvoke
      .mockResolvedValueOnce(undefined) // start
      .mockResolvedValueOnce({ output_dir: "C:\\out", failed_captures: 0 }) // stop
      .mockRejectedValueOnce(new Error("Upload failed")); // generate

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

    expect(result.current.status).toBe("error");
    expect(result.current.error).toContain("Upload failed");
  });

  // review-redaction D5: a refusal because of the boxes goes back to review,
  // not to the error screen whose Retry would repeat it.
  it("returns to review with the reason when the upload is refused over the boxes", async () => {
    mockInvoke
      .mockResolvedValueOnce(undefined) // start
      .mockResolvedValueOnce({ output_dir: "C:\\out", failed_captures: 0 }) // stop
      .mockRejectedValueOnce(
        "[redaction] Schritt 7 wurde nicht vollständig gelöscht",
      ); // generate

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
    expect(result.current.outputDir).toBe("C:\\out");
    expect(result.current.error).toBeNull();
    expect(result.current.reviewError).toBe(
      "Schritt 7 wurde nicht vollständig gelöscht",
    );
  });

  it("updates status message via setStatusMessage", async () => {
    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      result.current.setStatusMessage("Uploading...");
    });

    expect(result.current.statusMessage).toBe("Uploading...");
  });

  it("routes rate_limit errors to rate_limited status after review confirm", async () => {
    mockInvoke
      .mockResolvedValueOnce(undefined) // start
      .mockResolvedValueOnce({ output_dir: "C:\\out", failed_captures: 0 }) // stop
      .mockRejectedValueOnce(
        'Server error (429 Too Many Requests): {"error":"rate_limit","message":"Generation limit reached (10/10). Upgrade your plan for higher limits."}',
      );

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
    expect(result.current.error).toBeNull();
    expect(result.current.rateLimit).toEqual({ count: 10, limit: 10 });
  });

  it("setError routes rate_limit messages to rate_limited status", async () => {
    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      result.current.setError(
        '{"error":"rate_limit","message":"Generation limit reached (7/10). Upgrade your plan for higher limits."}',
      );
    });

    expect(result.current.status).toBe("rate_limited");
    expect(result.current.rateLimit).toEqual({ count: 7, limit: 10 });
  });

  it("setError falls through to error status for non-rate-limit errors", async () => {
    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      result.current.setError("Something else went wrong");
    });

    expect(result.current.status).toBe("error");
    expect(result.current.error).toBe("Something else went wrong");
  });

  it("error path preserves outputDir for retry-from-disk", async () => {
    const outputDir = "C:\\Users\\test\\output";
    const stopped = { output_dir: outputDir, failed_captures: 0 };
    mockInvoke
      .mockResolvedValueOnce(undefined) // start
      .mockResolvedValueOnce(stopped) // stop
      .mockRejectedValueOnce(new Error("Upload failed")); // generate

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

    expect(result.current.status).toBe("error");
    expect(result.current.outputDir).toBe(outputDir); // preserved
  });

  it("setRateLimited transitions directly to rate_limited with provided numbers", async () => {
    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      result.current.setRateLimited(10, 10);
    });

    expect(result.current.status).toBe("rate_limited");
    expect(result.current.rateLimit).toEqual({ count: 10, limit: 10 });
    expect(result.current.error).toBeNull();
  });

  it("dismissRateLimit returns to idle while preserving outputDir", async () => {
    const outputDir = "C:\\Users\\test\\output";
    const stopped = { output_dir: outputDir, failed_captures: 0 };
    mockInvoke
      .mockResolvedValueOnce(undefined) // start
      .mockResolvedValueOnce(stopped) // stop
      .mockRejectedValueOnce(
        '{"error":"rate_limit","message":"Generation limit reached (5/5)."}',
      );

    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    // Review -> confirm triggers the generation which fails with rate_limit
    await act(async () => {
      await result.current.confirmGeneration();
    });

    // Preconditions: rate_limited state with outputDir preserved
    expect(result.current.status).toBe("rate_limited");
    expect(result.current.outputDir).toBe(outputDir);
    expect(result.current.rateLimit).toEqual({ count: 5, limit: 5 });

    // Dismiss the rate-limit modal
    await act(async () => {
      result.current.dismissRateLimit();
    });

    expect(result.current.status).toBe("idle");
    expect(result.current.rateLimit).toBeNull();
    expect(result.current.outputDir).toBe(outputDir); // still preserved for retry-from-disk
  });
});

describe("useRecorder reportableError (design D6)", () => {
  it("offers a report for an error it cannot explain", async () => {
    const { result } = renderHook(() => useRecorder());
    act(() => result.current.setError("Upload failed: 500 - <html>"));
    await waitFor(() => expect(result.current.status).toBe("error"));
    expect(result.current.reportableError).toBe("Upload failed: 500 - <html>");
  });

  it("offers nothing for an expected outcome", async () => {
    const { result } = renderHook(() => useRecorder());
    act(() =>
      result.current.setError("Sitzung abgelaufen. Bitte erneut anmelden."),
    );
    await waitFor(() => expect(result.current.status).toBe("error"));
    expect(result.current.reportableError).toBeNull();
  });

  it("offers nothing while there is no error at all", () => {
    const { result } = renderHook(() => useRecorder());
    expect(result.current.reportableError).toBeNull();
  });

  /// The chain the review notice depends on: a capture failed during the
  /// recording, stop_recording returns the count, and it reaches the state the
  /// review screen reads. Each link was covered on its own; this is the joint.
  it("carries the failed-capture count from stop into review state", async () => {
    const outputDir = "C:\\Users\\test\\output";
    mockInvoke
      .mockResolvedValueOnce(undefined) // start
      .mockResolvedValueOnce({ output_dir: outputDir, failed_captures: 2 }); // stop

    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });

    expect(result.current.status).toBe("review");
    expect(result.current.failedCaptures).toBe(2);
  });

  it("reports no failures for a clean recording", async () => {
    const outputDir = "C:\\Users\\test\\output";
    mockInvoke
      .mockResolvedValueOnce(undefined)
      .mockResolvedValueOnce({ output_dir: outputDir, failed_captures: 0 });

    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });

    expect(result.current.failedCaptures).toBe(0);
  });

  /// The count belongs to the session it was measured in. A folder opened from
  /// disk is a different session, and inheriting the previous one's count made
  /// the review screen announce failures the folder never had -- and inflate
  /// its step total by them.
  it("drops the failed-capture count when a folder is opened from disk", async () => {
    mockInvoke
      .mockResolvedValueOnce(undefined) // start
      .mockResolvedValueOnce({
        output_dir: "/tmp/recorded",
        failed_captures: 2,
      }); // stop

    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });
    expect(result.current.failedCaptures).toBe(2);

    await act(async () => {
      await result.current.generateFromDir("/tmp/some-other-folder");
    });

    expect(result.current.status).toBe("review");
    expect(result.current.outputDir).toBe("/tmp/some-other-folder");
    expect(result.current.failedCaptures).toBe(0);
  });
});
