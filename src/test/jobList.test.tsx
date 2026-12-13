import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, act, fireEvent } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { JobList } from "../components/JobList";
import type { JobEntry } from "../lib/tauri";

const mockInvoke = vi.mocked(invoke);

const job = (over: Partial<JobEntry>): JobEntry => ({
  output_dir: "C:/SOP 2026-12-12 10-00-00",
  job_id: "j1",
  guide_title: "Rechnung buchen",
  created_at: "2026-12-12T10:00:00Z",
  state: "processing",
  ...over,
});

// Let the list_jobs promise resolve under fake timers.
const flush = () => act(async () => {});

describe("JobList", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    mockInvoke.mockReset();
  });
  afterEach(() => vi.useRealTimers());

  it("shows no list when there are no jobs (AC5)", async () => {
    mockInvoke.mockResolvedValue([]);
    const { container } = render(<JobList onResend={vi.fn()} />);
    await flush();
    expect(mockInvoke).toHaveBeenCalledWith("list_jobs");
    expect(container).toBeEmptyDOMElement();
  });

  it("shows nothing before the first answer arrives", () => {
    mockInvoke.mockReturnValue(new Promise(() => {}));
    const { container } = render(<JobList onResend={vi.fn()} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("lists each job by title with its state (AC1, AC2)", async () => {
    mockInvoke.mockResolvedValue([
      job({ job_id: "a", guide_title: "Erste", state: "queued" }),
      job({ job_id: "b", guide_title: "Zweite", state: "processing" }),
      job({ job_id: "c", guide_title: "Dritte", state: "completed" }),
    ]);
    render(<JobList onResend={vi.fn()} />);
    await flush();
    expect(screen.getByText("In Bearbeitung")).toBeInTheDocument();
    expect(screen.getByText("Erste")).toBeInTheDocument();
    expect(screen.getAllByText("wird verarbeitet")).toHaveLength(2);
    expect(screen.getByText("fertig")).not.toHaveClass("text-danger");
    expect(screen.queryByText("erneut senden")).not.toBeInTheDocument();
  });

  it("shows a failed job with the server's error text as is (AC3)", async () => {
    mockInvoke.mockResolvedValue([
      job({ state: "failed", error: "PII gefunden: E-Mail {x}" }),
    ]);
    render(<JobList onResend={vi.fn()} />);
    await flush();
    expect(screen.getByText("fehlgeschlagen")).toHaveClass("text-danger");
    expect(screen.getByText("PII gefunden: E-Mail {x}")).toBeInTheDocument();
  });

  it("sends a failed job's folder again on 'erneut senden' (AC4)", async () => {
    mockInvoke.mockResolvedValue([
      job({ output_dir: "C:/rec-failed", state: "failed", error: "x" }),
    ]);
    const onResend = vi.fn();
    render(<JobList onResend={onResend} />);
    await flush();
    fireEvent.click(screen.getByText("erneut senden"));
    expect(onResend).toHaveBeenCalledWith("C:/rec-failed");
  });

  it("refreshes every 5 s and stops on unmount", async () => {
    mockInvoke.mockResolvedValueOnce([job({ state: "processing" })]);
    mockInvoke.mockResolvedValue([job({ state: "completed" })]);
    const { unmount } = render(<JobList onResend={vi.fn()} />);
    await flush();
    expect(screen.getByText("wird verarbeitet")).toBeInTheDocument();
    await act(async () => {
      vi.advanceTimersByTime(5_000);
    });
    expect(screen.getByText("fertig")).toBeInTheDocument();
    expect(mockInvoke).toHaveBeenCalledTimes(2);
    unmount();
    await act(async () => {
      vi.advanceTimersByTime(15_000);
    });
    expect(mockInvoke).toHaveBeenCalledTimes(2);
  });
});
