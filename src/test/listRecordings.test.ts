import { describe, it, expect, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { listRecordings, type RecordingList } from "../lib/recordingFile";

describe("listRecordings", () => {
  it("asks the backend's list_recordings and returns its answer", async () => {
    const list: RecordingList = { recordings: [], count: 0, total_bytes: 0 };
    vi.mocked(invoke).mockResolvedValueOnce(list);
    await expect(listRecordings()).resolves.toBe(list);
    expect(invoke).toHaveBeenCalledWith("list_recordings");
  });
});
