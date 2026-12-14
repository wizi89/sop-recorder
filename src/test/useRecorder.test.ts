import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { useRecorder } from "../hooks/useRecorder";
import { mockCommands } from "./mockCommands";

const mockInvoke = vi.mocked(invoke);
const ID = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";

/** Stop ends into the recording file `ID`; `run_generation` answers with
 *  `generate`, a throw rejecting it. */
function recordsThen(generate: () => unknown = () => "done", failed = 0) {
  mockCommands({
    stop_recording: () => ({ recording_id: ID, failed_captures: failed }),
    run_generation: generate,
  });
}

describe("useRecorder", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("starts in idle state", () => {
    const { result } = renderHook(() => useRecorder());
    expect(result.current.status).toBe("idle");
    expect(result.current.recordingId).toBeNull();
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
        : Promise.resolve({ recording_id: ID, failed_captures: 0 }),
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
    recordsThen();

    const { result } = renderHook(() => useRecorder());

    await act(async () => {
      await result.current.start();
    });

    await act(async () => {
      await result.current.stop();
    });

    // Stop now transitions to review, NOT directly to processing/done
    expect(result.current.status).toBe("review");
    expect(result.current.recordingId).toBe(ID);

    await act(async () => {
      await result.current.confirmGeneration();
    });

    expect(result.current.status).toBe("done");
    expect(result.current.recordingId).toBe(ID);
    expect(result.current.statusMessage).toBe("");
    expect(mockInvoke).toHaveBeenCalledWith("stop_recording");
    expect(mockInvoke).toHaveBeenCalledWith("run_generation", {
      recordingId: ID,
    });
  });

  it("a handed-off generation returns to idle at once, ready for the next recording", async () => {
    recordsThen(() => "handed_off");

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
    expect(result.current.recordingId).toBeNull();

    mockInvoke.mockResolvedValueOnce(undefined); // start_recording
    await act(async () => {
      await result.current.start();
    });
    expect(result.current.status).toBe("recording");
  });

  it("cancelFromReview discards session and returns to idle", async () => {
    recordsThen();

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
    expect(result.current.recordingId).toBeNull();
    // run_generation was NOT called
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "run_generation",
      expect.anything(),
    );
    // and the recording file is deleted
    expect(mockInvoke).toHaveBeenCalledWith("delete_recording", {
      recordingId: ID,
    });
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
    recordsThen(() => {
      throw new Error("Upload failed");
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

    expect(result.current.status).toBe("error");
    expect(result.current.error).toContain("Upload failed");
  });

  // review-redaction D5: a refusal because of the boxes goes back to review,
  // not to the error screen whose Retry would repeat it.
  it("returns to review with the reason when the upload is refused over the boxes", async () => {
    recordsThen(() => {
      throw "[redaction] Schritt 7 wurde nicht vollständig gelöscht";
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
    expect(result.current.recordingId).toBe(ID);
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
    recordsThen(() => {
      throw 'Server error (429 Too Many Requests): {"error":"rate_limit","message":"Generation limit reached (10/10). Upgrade your plan for higher limits."}';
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

  it("error path keeps the recording id for Retry", async () => {
    recordsThen(() => {
      throw new Error("Upload failed");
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

    expect(result.current.status).toBe("error");
    expect(result.current.recordingId).toBe(ID); // preserved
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

  it("dismissRateLimit returns to idle while keeping the recording id", async () => {
    recordsThen(() => {
      throw '{"error":"rate_limit","message":"Generation limit reached (5/5)."}';
    });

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

    // Preconditions: rate_limited state with the recording id kept
    expect(result.current.status).toBe("rate_limited");
    expect(result.current.recordingId).toBe(ID);
    expect(result.current.rateLimit).toEqual({ count: 5, limit: 5 });

    // Dismiss the rate-limit modal
    await act(async () => {
      result.current.dismissRateLimit();
    });

    expect(result.current.status).toBe("idle");
    expect(result.current.rateLimit).toBeNull();
    expect(result.current.recordingId).toBe(ID); // still preserved for retry-from-disk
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
    recordsThen(undefined, 2);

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
    recordsThen();

    const { result } = renderHook(() => useRecorder());
    await act(async () => {
      await result.current.start();
    });
    await act(async () => {
      await result.current.stop();
    });

    expect(result.current.failedCaptures).toBe(0);
  });
});
