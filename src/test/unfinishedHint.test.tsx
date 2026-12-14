import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { RecorderScreen } from "../components/RecorderScreen";
import type { RecordingEntry } from "../lib/recordingFile";

const recording = (over: Partial<RecordingEntry>): RecordingEntry => ({
  id: "00000000-0000-4000-8000-000000000001",
  title: "Rechnung buchen",
  started_at: "2026-12-14T09:41:00+01:00",
  stopped_at: "2026-12-14T09:45:00+01:00",
  last_step_at: null,
  step_count: 3,
  bytes: 1024,
  state: "not_sent",
  job_state: null,
  server_text: null,
  generated: false,
  guide_folder: null,
  too_new: false,
  broken: false,
  ...over,
});

let recordings: RecordingEntry[];

const props = {
  email: "user@test.com",
  status: "idle" as const,
  statusMessage: "",
  error: null,
  outputDir: null,
  onStart: vi.fn(),
  onSignOut: vi.fn(),
  onOpenSettings: vi.fn(),
  onOpenFolder: vi.fn(),
  onRetry: vi.fn(),
  onDismissPii: vi.fn(),
  onDismissRateLimit: vi.fn(),
  onConfirmGeneration: vi.fn(),
  onCancelFromReview: vi.fn(),
  onLaterFromReview: vi.fn(),
  version: "0.0.0",
};

/** Let a read of the list resolve and the next poll come. */
const nextPoll = () =>
  act(async () => {
    vi.advanceTimersByTime(5_000);
  });

describe("the start screen's hint", () => {
  beforeEach(() => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    recordings = [];
    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === "list_recordings")
        return {
          recordings,
          count: recordings.length,
          total_bytes: 0,
        };
      return;
    });
    vi.mocked(WebviewWindow).getByLabel = vi.fn(async () => null);
  });
  afterEach(() => vi.useRealTimers());

  it("leads to the Aufnahmen page while an unfinished recording exists, and goes when none is left", async () => {
    recordings = [recording({ title: "Rechnung buchen" })];
    render(<RecorderScreen {...props} />);

    expect(
      await screen.findByText("„Rechnung buchen“ wurde noch nicht gesendet."),
    ).toBeInTheDocument();
    await userEvent
      .setup({ advanceTimers: vi.advanceTimersByTime })
      .click(screen.getByRole("button", { name: "Anzeigen" }));
    expect(WebviewWindow).toHaveBeenCalledWith(
      "settings",
      expect.objectContaining({
        url: "index.html?page=settings&section=recordings",
      }),
    );

    recordings = [];
    await nextPoll();
    expect(screen.queryByText(/noch nicht gesendet/)).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Anzeigen" }),
    ).not.toBeInTheDocument();
  });

  it("shows a job that failed while the app was closed once the catch-up saved it, at the first start", async () => {
    // At start the job still reads as running; the catch-up then saves its failure.
    recordings = [
      recording({
        title: "Urlaub",
        state: "processing",
        job_state: "processing",
      }),
    ];
    render(<RecorderScreen {...props} />);
    await nextPoll();
    expect(screen.queryByRole("button", { name: "Anzeigen" })).toBeNull();

    recordings = [
      recording({
        title: "Urlaub",
        state: "failed",
        job_state: "failed",
        server_text: "Zeitüberschreitung",
      }),
    ];
    await nextPoll();
    expect(
      screen.getByText(
        "Die Anleitung zu „Urlaub“ konnte nicht erstellt werden.",
      ),
    ).toBeInTheDocument();
  });

  it("counts several recordings in one line", async () => {
    recordings = [
      recording({ id: "a" }),
      recording({ id: "b", state: "failed", job_state: "failed" }),
      recording({ id: "c", state: "done", generated: true }),
      recording({ id: "d", broken: true }),
    ];
    render(<RecorderScreen {...props} />);
    expect(
      await screen.findByText(
        "2 Aufnahmen wurden nicht gesendet oder sind fehlgeschlagen.",
      ),
    ).toBeInTheDocument();
  });

  it("is not shown, and the list not read, while a guide is being sent", async () => {
    recordings = [recording({})];
    render(<RecorderScreen {...props} status="processing" />);
    await nextPoll();
    expect(screen.queryByRole("button", { name: "Anzeigen" })).toBeNull();
    expect(invoke).not.toHaveBeenCalledWith("list_recordings");
  });
});
