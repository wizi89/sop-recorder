import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { ReviewScreen } from "../components/ReviewScreen";

// The steps' names in this test; the recording file knows only the numbers.
const PATHS = ["step_01", "step_02", "step_03"];
let records: unknown[];

beforeEach(() => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "recording_steps") return records;
    if (cmd === "recording_unrecorded") return [];
    if (cmd === "recording_boxes")
      return { steps: {}, leftover_steps: [], unreadable: null };
    if (cmd === "recording_screenshot") return [1, 2, 3];
    if (cmd === "get_pipelines") return [];
    return;
  });
});

const step = (path: string) => PATHS.indexOf(path) + 1;
const ok = (path: string) => ({
  step: step(path),
  capture_scope: "window",
  password_check: "ok",
});

async function renderReview() {
  const onConfirm = vi.fn();
  render(
    <ReviewScreen
      recording={{ kind: "file", id: "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09" }}
      captureCount={3}
      elapsedSec={10}
      onConfirm={onConfirm}
      onCancel={() => {}}
    />,
  );
  await waitFor(() =>
    expect(screen.getAllByAltText(/^Schritt \d+$/)).toHaveLength(3),
  );
  return onConfirm;
}

const generate = () => screen.getByRole("button", { name: "Generieren" });

describe("review marks", () => {
  it("says before submitting how the recording is handled", async () => {
    records = [ok(PATHS[0]), ok(PATHS[1]), ok(PATHS[2])];
    await renderReview();
    expect(
      screen.getByText(
        "Deine Aufnahme wird verschlüsselt übertragen. Der Ton wird nach der Verarbeitung vom Server gelöscht. Screenshots und Transkript bleiben dort verschlüsselt gespeichert. Löschst du die Anleitung, werden sie entfernt, aus Sicherungskopien erst später.",
      ),
    ).toBeInTheDocument();
  });

  it("marks flagged and fallback steps and needs the confirmation", async () => {
    records = [
      {
        step: 1,
        capture_scope: "window",
        password_check: "flagged",
      },
      ok(PATHS[1]),
      {
        step: 3,
        capture_scope: "monitor_fallback",
        password_check: "ok",
      },
    ];
    const onConfirm = await renderReview();
    expect(screen.getAllByText("Prüfen")).toHaveLength(2);
    expect(generate()).toBeDisabled();

    await userEvent
      .setup()
      .click(screen.getByLabelText("Ich habe die markierten Schritte geprüft"));
    expect(generate()).toBeEnabled();
    await userEvent.setup().click(generate());
    expect(onConfirm).toHaveBeenCalled();
  });

  it("marks a step from a partial window list with password masking off", async () => {
    records = [
      { ...ok(PATHS[0]), password_check: "off", window_list_partial: true },
      { ...ok(PATHS[1]), password_check: "off" },
      ok(PATHS[2]),
    ];
    await renderReview();
    expect(screen.getAllByText("Prüfen")).toHaveLength(1);
    expect(generate()).toBeDisabled();
  });

  it("shows no confirmation when nothing is marked", async () => {
    records = PATHS.map(ok);
    await renderReview();
    expect(screen.queryByText("Prüfen")).not.toBeInTheDocument();
    expect(
      screen.queryByLabelText("Ich habe die markierten Schritte geprüft"),
    ).not.toBeInTheDocument();
    expect(generate()).toBeEnabled();
  });

  it("marks every step whose capture record is unknown", async () => {
    records = PATHS.map((path) => ({
      step: step(path),
      capture_scope: "unknown",
      password_check: "unknown",
    }));
    await renderReview();
    expect(screen.getAllByText("Prüfen")).toHaveLength(3);
    expect(generate()).toBeDisabled();
  });
});
