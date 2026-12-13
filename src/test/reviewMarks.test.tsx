import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { ReviewScreen } from "../components/ReviewScreen";

const PATHS = ["/tmp/step_01.png", "/tmp/step_02.png", "/tmp/step_03.png"];
let records: unknown[] | "fail";

beforeEach(() => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "list_session_screenshots")
      return PATHS.map((path, i) => ({ step: i + 1, path }));
    if (cmd === "load_redactions")
      return { steps: {}, leftover_steps: [], unreadable: null };
    if (cmd === "list_capture_records") {
      if (records === "fail") throw new Error("sidecars unreadable");
      return records;
    }
    if (cmd === "read_screenshot_bytes") return [1, 2, 3];
    if (cmd === "get_pipelines") return [];
    return;
  });
});

const step = (path: string) => PATHS.indexOf(path) + 1;
const ok = (path: string) => ({
  step: step(path),
  path,
  capture_scope: "window",
  password_check: "ok",
});

async function renderReview() {
  const onConfirm = vi.fn();
  render(
    <ReviewScreen
      recording={{ kind: "folder", path: "/tmp" }}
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
        "Deine Aufnahme wird verschlüsselt übertragen und nach der Verarbeitung vom Server gelöscht.",
      ),
    ).toBeInTheDocument();
  });

  it("marks flagged and fallback steps and needs the confirmation", async () => {
    records = [
      {
        step: 1,
        path: PATHS[0],
        capture_scope: "window",
        password_check: "flagged",
      },
      ok(PATHS[1]),
      {
        step: 3,
        path: PATHS[2],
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

  it("lists the folder and marks every step when the records cannot be read", async () => {
    records = "fail";
    await renderReview();
    expect(screen.getAllByText("Prüfen")).toHaveLength(3);
    expect(generate()).toBeDisabled();
  });

  it("marks every step of a legacy recording", async () => {
    records = PATHS.map((path) => ({
      step: step(path),
      path,
      capture_scope: "unknown",
      password_check: "unknown",
    }));
    await renderReview();
    expect(screen.getAllByText("Prüfen")).toHaveLength(3);
    expect(generate()).toBeDisabled();
  });
});
