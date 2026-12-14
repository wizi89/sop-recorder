import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, waitFor, fireEvent } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { ReviewScreen } from "../components/ReviewScreen";

/**
 * The review screen on a recording file (ADR-0007): every read and edit goes
 * to the file's commands, addressed by the recording's id and a step number.
 * The folder side is covered by reviewRedaction, reviewMarks and
 * unrecordedWindows.
 */

const ID = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
let steps: number[];
let stored: Record<string, number[][]>;
let unreadable: string | null;
let deleteFails: boolean;
let saveGate: Promise<void> | null;
const calls: Array<[string, unknown]> = [];

beforeEach(() => {
  steps = [1, 2, 4];
  stored = {};
  unreadable = null;
  deleteFails = false;
  saveGate = null;
  calls.length = 0;
  global.URL.createObjectURL = vi.fn(() => "blob:fake");
  global.URL.revokeObjectURL = vi.fn();
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    const a = (args ?? {}) as { step: number; boxes: number[][] };
    calls.push([cmd, args]);
    switch (cmd) {
      case "recording_steps":
        return steps.map((step) => ({
          step,
          capture_scope: "window",
          password_check: step === 1 ? "flagged" : "ok",
          window_list_partial: false,
          timestamp_seconds: step * 10,
        }));
      case "recording_screenshot":
        return [1, 2, 3];
      case "recording_unrecorded":
        return [
          {
            window: { kind: "app", name: "Setup Tool X" },
            start_seconds: 22,
            end_seconds: 30,
          },
        ];
      case "recording_boxes":
        return {
          steps: unreadable ? {} : { ...stored },
          leftover_steps: [],
          unreadable,
        };
      case "save_recording_boxes":
        if (saveGate) await saveGate;
        stored[a.step] = a.boxes;
        return a.boxes;
      case "delete_recording_step":
        steps = steps.filter((n) => n !== a.step);
        delete stored[a.step];
        if (deleteFails) throw "database is locked";
        return;
      case "reset_recording_boxes":
        unreadable = null;
        stored = {};
        return;
      case "get_pipelines":
        return [];
      case "get_selected_pipeline":
        return "";
      default:
        return undefined;
    }
  });
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({
    x: 0,
    y: 0,
    left: 0,
    top: 0,
    width: 200,
    height: 100,
    right: 200,
    bottom: 100,
    toJSON: () => ({}),
  } as DOMRect);
  Object.defineProperty(HTMLImageElement.prototype, "naturalWidth", {
    configurable: true,
    get: () => 400,
  });
  Object.defineProperty(HTMLImageElement.prototype, "naturalHeight", {
    configurable: true,
    get: () => 200,
  });
});

afterEach(() => {
  vi.restoreAllMocks();
});

async function renderReview(onCancel = () => {}, onLater = () => {}) {
  render(
    <ReviewScreen
      recording={{ kind: "file", id: ID }}
      captureCount={3}
      elapsedSec={10}
      onConfirm={() => {}}
      onCancel={onCancel}
      onLater={onLater}
    />,
  );
  await waitFor(() =>
    expect(screen.queryByText("Screenshots werden geladen...")).toBeNull(),
  );
}

async function openStep(n: number) {
  await userEvent.setup().click(screen.getByAltText(`Schritt ${n}`));
  fireEvent.load(screen.getByAltText(`Schritt ${n}, vergrößert`));
}

const folderCommands = [
  "list_capture_records",
  "list_session_screenshots",
  "load_redactions",
  "load_unrecorded",
  "read_screenshot_bytes",
  "save_redactions",
  "reset_redactions",
  "delete_step",
];

describe("review screen on a recording file", () => {
  it("opens with every step, its review marks and its limbos", async () => {
    await renderReview();
    for (const n of [1, 2, 4])
      expect(screen.getByText(`Schritt ${n}`)).toBeInTheDocument();
    expect(screen.getAllByText("Prüfen")).toHaveLength(1);
    expect(
      screen.getByText(/Nicht aufgenommen: Setup Tool X/),
    ).toBeInTheDocument();
    for (const cmd of [
      "recording_steps",
      "recording_boxes",
      "recording_unrecorded",
    ])
      expect(calls).toContainEqual([cmd, { recordingId: ID }]);
    expect(calls).toContainEqual([
      "recording_screenshot",
      { recordingId: ID, step: 4 },
    ]);
    expect(calls.some(([c]) => folderCommands.includes(c))).toBe(false);
  });

  it("saves a drawn box to the file by id and step", async () => {
    await renderReview();
    await openStep(2);
    const frame = screen.getByTestId("redaction-frame");
    fireEvent.pointerDown(frame, {
      button: 0,
      clientX: 10,
      clientY: 10,
      pointerId: 1,
    });
    fireEvent.pointerMove(frame, { clientX: 30, clientY: 20, pointerId: 1 });
    fireEvent.pointerUp(frame, { clientX: 30, clientY: 20, pointerId: 1 });
    await waitFor(() =>
      expect(calls).toContainEqual([
        "save_recording_boxes",
        { recordingId: ID, step: 2, boxes: [[20, 20, 40, 20]] },
      ]),
    );
  });

  it("deletes a step from the file, keeping the other numbers", async () => {
    await renderReview();
    await openStep(2);
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "Schritt löschen" }));
    await user.click(screen.getByRole("button", { name: "Löschen" }));
    await waitFor(() => expect(screen.queryByText("Schritt 2")).toBeNull());
    expect(screen.getByText("Schritt 1")).toBeInTheDocument();
    expect(screen.getByText("Schritt 4")).toBeInTheDocument();
    expect(calls).toContainEqual([
      "delete_recording_step",
      { recordingId: ID, step: 2 },
    ]);
  });

  it("after a failed delete, the file decides which steps are left", async () => {
    deleteFails = true;
    await renderReview();
    await openStep(2);
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "Schritt löschen" }));
    await user.click(screen.getByRole("button", { name: "Löschen" }));
    await waitFor(() =>
      expect(
        screen.getByText(/Schritt 2 konnte nicht gelöscht werden/),
      ).toBeInTheDocument(),
    );
    // The step is gone from the file, so the resync drops it from the strip.
    await waitFor(() => expect(screen.queryByText("Schritt 2")).toBeNull());
    expect(screen.getByText("Schritt 4")).toBeInTheDocument();
  });

  it("resets unreadable boxes in the file", async () => {
    unreadable = "no such column";
    await renderReview();
    const user = userEvent.setup();
    await user.click(
      screen.getByRole("button", { name: "Schwärzungen zurücksetzen" }),
    );
    await user.click(screen.getByRole("button", { name: "Löschen" }));
    await waitFor(() => expect(screen.queryByText(/nicht lesbar/)).toBeNull());
    expect(calls).toContainEqual([
      "reset_recording_boxes",
      { recordingId: ID },
    ]);
  });

  it("keeps Generate closed until Generate reads the recording file", async () => {
    steps = [2];
    await renderReview();
    expect(screen.getByRole("button", { name: "Generieren" })).toBeDisabled();
  });

  it("Verwerfen deletes the file only after a confirmation", async () => {
    const onCancel = vi.fn();
    await renderReview(onCancel);
    const user = userEvent.setup();

    await user.click(screen.getByRole("button", { name: "Verwerfen" }));
    expect(onCancel).not.toHaveBeenCalled();
    expect(screen.getByText(/Aufnahme endgültig löschen\?/)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Abbrechen" }));
    expect(screen.queryByText(/Aufnahme endgültig löschen\?/)).toBeNull();
    expect(onCancel).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Verwerfen" }));
    await user.click(screen.getByRole("button", { name: "Löschen" }));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("Später keeps the recording: it calls onLater, never onCancel", async () => {
    const onCancel = vi.fn();
    const onLater = vi.fn();
    await renderReview(onCancel, onLater);

    await userEvent
      .setup()
      .click(screen.getByRole("button", { name: "Später" }));
    expect(onLater).toHaveBeenCalledTimes(1);
    expect(onCancel).not.toHaveBeenCalled();
    expect(calls.map(([cmd]) => cmd)).not.toContain("delete_recording");
  });

  it("Später waits for a running box save, as Generate does", async () => {
    let release = () => {};
    saveGate = new Promise((r) => {
      release = r;
    });
    await renderReview();
    await openStep(2);
    const frame = screen.getByTestId("redaction-frame");
    fireEvent.pointerDown(frame, {
      button: 0,
      clientX: 10,
      clientY: 10,
      pointerId: 1,
    });
    fireEvent.pointerMove(frame, { clientX: 30, clientY: 20, pointerId: 1 });
    fireEvent.pointerUp(frame, { clientX: 30, clientY: 20, pointerId: 1 });
    const later = screen.getByRole("button", { name: "Später", hidden: true });
    await waitFor(() => expect(later).toBeDisabled());
    release();
    await waitFor(() => expect(later).toBeEnabled());
  });

  it("a recording folder offers no Später: the Aufnahmen page does not list it", () => {
    render(
      <ReviewScreen
        recording={{ kind: "folder", path: "C:\\out\\SOP" }}
        captureCount={3}
        elapsedSec={10}
        onConfirm={() => {}}
        onCancel={() => {}}
        onLater={() => {}}
      />,
    );
    expect(screen.getByRole("button", { name: "Verwerfen" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Später" })).toBeNull();
  });
});
