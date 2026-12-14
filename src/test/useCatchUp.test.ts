import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { useCatchUp } from "../hooks/useCatchUp";

const mockInvoke = vi.mocked(invoke);

const settle = () => act(async () => new Promise((r) => setTimeout(r, 0)));

describe("useCatchUp", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
    mockInvoke.mockResolvedValue(undefined);
  });

  it("waits until the app is ready, then catches up once per start", async () => {
    const { rerender } = renderHook(({ ready }) => useCatchUp(ready), {
      initialProps: { ready: false },
    });
    await settle();
    expect(mockInvoke).not.toHaveBeenCalled();

    rerender({ ready: true });
    await settle();
    rerender({ ready: false });
    rerender({ ready: true });
    await settle();
    const calls = (cmd: string) =>
      mockInvoke.mock.calls.filter(([c]) => c === cmd).length;
    expect(calls("catch_up_jobs")).toBe(1);
  });

  it("asks nothing about an unfinished recording", async () => {
    renderHook(() => useCatchUp(true));
    await settle();
    expect(mockInvoke.mock.calls.map(([c]) => c)).toEqual(["catch_up_jobs"]);
  });

  it("a failed catch-up is not thrown at the app", async () => {
    mockInvoke.mockRejectedValue(new Error("offline"));
    renderHook(() => useCatchUp(true));
    await settle();
    expect(mockInvoke).toHaveBeenCalledWith("catch_up_jobs");
  });
});
