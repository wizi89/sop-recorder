import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { SettingsPage } from "../components/SettingsPage";
import type { RecordingEntry, RecordingList } from "../lib/recordingFile";

const recording = (over: Partial<RecordingEntry>): RecordingEntry => ({
  id: "00000000-0000-4000-8000-000000000001",
  title: "Rechnung buchen",
  started_at: "2026-12-14T09:41:00+01:00",
  stopped_at: "2026-12-14T09:45:00+01:00",
  last_step_at: "2026-12-14T09:44:30+01:00",
  step_count: 12,
  bytes: 1024 * 1024,
  state: "not_sent",
  job_state: null,
  server_text: null,
  generated: false,
  guide_folder: null,
  too_new: false,
  broken: false,
  ...over,
});

const listOf = (recordings: RecordingEntry[]): RecordingList => ({
  recordings,
  count: recordings.length,
  total_bytes: recordings.reduce((sum, r) => sum + r.bytes, 0),
});

let recordings: () => RecordingList;
let deleteRecording: (id: string) => Promise<void>;

beforeEach(() => {
  recordings = () => listOf([]);
  deleteRecording = async () => {};
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === "get_settings")
      return { output_dir: "", logs_dir: "", hide_from_screenshots: true };
    if (cmd === "get_quota")
      return { count: 0, limit: 10, remaining: 10, features: {} };
    if (cmd === "are_error_reports_forced_off") return false;
    if (cmd === "list_recordings") return recordings();
    if (cmd === "delete_recording")
      return deleteRecording((args as { recordingId: string }).recordingId);
    return;
  });
});

const showPage = () =>
  render(<SettingsPage isDev={false} section="recordings" />);

/** The rows of "Alle Aufnahmen", once the list has arrived. */
const allRows = async () => {
  const region = await screen.findByRole("region", { name: "Alle Aufnahmen" });
  return within(region).getAllByRole("listitem");
};

const buttonNames = (row: HTMLElement) =>
  within(row)
    .queryAllByRole("button")
    .map((b) => b.textContent || b.getAttribute("title"));

describe("the Aufnahmen page", () => {
  it("is the first page in the sidebar and has no Speichern footer", async () => {
    showPage();
    const tabs = screen.getAllByRole("tab");
    expect(tabs[0]).toHaveTextContent("Aufnahmen");
    expect(tabs[0]).toHaveAttribute("aria-selected", "true");
    expect(
      await screen.findByRole("heading", { name: "Aufnahmen" }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Speichern" }),
    ).not.toBeInTheDocument();
  });

  it("shows a running and a failed job on top, the failed one with the server's text and Erneut senden", async () => {
    const running = recording({
      id: "00000000-0000-4000-8000-00000000000a",
      title: "Lieferant anlegen",
      state: "processing",
      job_state: "processing",
    });
    const failed = recording({
      id: "00000000-0000-4000-8000-00000000000b",
      title: "Urlaub beantragen",
      state: "failed",
      job_state: "failed",
      server_text: "PII gefunden: E-Mail {x}",
    });
    recordings = () => listOf([running, failed]);
    showPage();

    const sent = await screen.findByRole("region", {
      name: "An den Server gesendet",
    });
    const [runningRow, failedRow] = within(sent).getAllByRole("listitem");
    expect(runningRow).toHaveTextContent("Lieferant anlegen");
    expect(runningRow).toHaveTextContent("in Bearbeitung");
    expect(within(runningRow).queryByRole("button")).not.toBeInTheDocument();
    expect(failedRow).toHaveTextContent("fehlgeschlagen");
    expect(failedRow).toHaveTextContent("PII gefunden: E-Mail {x}");

    await userEvent
      .setup()
      .click(within(failedRow).getByRole("button", { name: /Erneut senden/ }));
    expect(emit).toHaveBeenCalledWith("recordings:open", {
      id: failed.id,
    });
  });

  it("cuts a long server text to three lines until Mehr anzeigen", async () => {
    const trace = `Fehler beim Erstellen: ${"x".repeat(400)}`;
    recordings = () =>
      listOf([
        recording({ state: "failed", job_state: "failed", server_text: trace }),
      ]);
    showPage();
    const text = await screen.findByText(trace);
    expect(text).toHaveClass("line-clamp-3");
    await userEvent
      .setup()
      .click(screen.getByRole("button", { name: "Mehr anzeigen" }));
    expect(text).not.toHaveClass("line-clamp-3");
    expect(
      screen.getByRole("button", { name: "Weniger anzeigen" }),
    ).toHaveAttribute("aria-expanded", "true");
  });

  it("shows why the main window would not open a recording", async () => {
    recordings = () => listOf([recording({ title: "Entwurf" })]);
    showPage();
    await allRows();
    const call = vi
      .mocked(listen)
      .mock.calls.find((c) => c[0] === "recordings:open_refused");
    if (!call) throw new Error("nobody listens to recordings:open_refused");
    const handler = call[1] as (e: {
      payload: { id: string; reason: string };
    }) => void;
    act(() =>
      handler({ payload: { id: "x", reason: "Eine Aufnahme läuft gerade." } }),
    );
    expect(screen.getByText("Eine Aufnahme läuft gerade.")).toBeVisible();
  });

  it("says so when the server gave no reason for a failed job", async () => {
    recordings = () =>
      listOf([recording({ state: "failed", job_state: "failed" })]);
    showPage();
    const sent = await screen.findByRole("region", {
      name: "An den Server gesendet",
    });
    expect(sent).toHaveTextContent("Der Server hat keinen Grund genannt.");
  });

  it("offers each state's actions, and none of open or deletion while its job runs", async () => {
    recordings = () =>
      listOf([
        recording({ id: "a", title: "Unfertig", state: "not_sent" }),
        recording({
          id: "b",
          title: "Läuft",
          state: "processing",
          job_state: "processing",
        }),
        recording({
          id: "c",
          title: "Fehlgeschlagen",
          state: "failed",
          job_state: "failed",
        }),
        recording({
          id: "d",
          title: "Neu erstellt, fehlgeschlagen",
          state: "failed",
          job_state: "failed",
          generated: true,
        }),
        recording({
          id: "e",
          title: "Fertig",
          state: "done",
          job_state: "completed",
          generated: true,
          guide_folder: "C:/Anleitungen/2026-12-14 09-41 Fertig",
        }),
        recording({ id: "f", title: null, started_at: null, broken: true }),
        recording({ id: "g", title: null, started_at: null, too_new: true }),
      ]);
    showPage();

    const rows = await allRows();
    expect(rows.map(buttonNames)).toEqual([
      ["Öffnen", "Verwerfen"],
      [],
      ["Erneut senden", "Verwerfen"],
      ["Erneut senden", "Löschen"],
      ["Öffnen", "Anleitungsordner anzeigen", "Löschen"],
      ["Löschen"],
      ["Löschen"],
    ]);
    expect(
      rows.map(
        (r) =>
          within(r).queryByText(
            /^(unfertig|in Bearbeitung|fehlgeschlagen|fertig|beschädigt|neuere Version)$/,
          )?.textContent ?? null,
      ),
    ).toEqual([
      "unfertig",
      "in Bearbeitung",
      "fehlgeschlagen",
      "fehlgeschlagen",
      "fertig",
      "beschädigt",
      "neuere Version",
    ]);
    expect(rows[5]).toHaveTextContent("Unbekannte Aufnahme");
    expect(rows[6]).toHaveTextContent("Unbekannte Aufnahme");
    expect(rows[6]).toHaveTextContent("Zum Öffnen CogniClone aktualisieren");

    const user = userEvent.setup();
    await user.click(within(rows[0]).getByRole("button", { name: /Öffnen/ }));
    expect(emit).toHaveBeenCalledWith("recordings:open", { id: "a" });
    await user.click(
      within(rows[4]).getByRole("button", {
        name: /Anleitungsordner anzeigen/,
      }),
    );
    expect(revealItemInDir).toHaveBeenCalledWith(
      "C:/Anleitungen/2026-12-14 09-41 Fertig",
    );
  });

  it("shows each recording's date, time and size, and the count and total size", async () => {
    recordings = () =>
      listOf([
        recording({ id: "a", bytes: 2 * 1024 * 1024 }),
        recording({ id: "b", bytes: 1024 * 1024 }),
      ]);
    showPage();
    const rows = await allRows();
    expect(rows[0]).toHaveTextContent(/14\.12\.2026, \d\d:\d\d · 2,0 MB/);
    expect(
      screen.getByText("2 Aufnahmen auf diesem PC · 3,0 MB"),
    ).toBeInTheDocument();
  });

  it("confirms a deletion with what the ADR says, and the recording is gone after confirming", async () => {
    const done = recording({
      id: "00000000-0000-4000-8000-0000000000d0",
      title: "Fertig",
      state: "done",
      generated: true,
    });
    const keep = recording({ id: "k", title: "Bleibt" });
    let list = [done, keep];
    recordings = () => listOf(list);
    deleteRecording = async (id) => {
      list = list.filter((r) => r.id !== id);
    };
    showPage();
    const user = userEvent.setup();
    const [doneRow] = await allRows();
    await user.click(within(doneRow).getByRole("button", { name: /Löschen/ }));

    const dialog = screen.getByRole("dialog", { name: "„Fertig“ löschen?" });
    expect(dialog).toHaveTextContent(
      "Aus den Originaldaten lässt sich die Anleitung danach nicht mehr neu erstellen.",
    );
    expect(dialog).toHaveTextContent(
      "Die Anleitung im Ausgabeordner und auf dem Server bleibt erhalten.",
    );
    expect(
      within(dialog).getByRole("button", { name: "Abbrechen" }),
    ).toHaveFocus();

    await user.click(within(dialog).getByRole("button", { name: "Löschen" }));
    expect(invoke).toHaveBeenCalledWith("delete_recording", {
      recordingId: done.id,
    });
    await waitFor(() =>
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument(),
    );
    expect(screen.queryByText("Fertig")).not.toBeInTheDocument();
    expect(screen.getByText("Bleibt")).toBeInTheDocument();
    expect(screen.getByText("„Fertig“ wurde gelöscht.")).toBeVisible();
    // The focus goes to the row that took the deleted one's place.
    expect(
      screen.getByRole("button", { name: "Öffnen: Bleibt" }),
    ).toHaveFocus();
  });

  it("deletes a file from a newer app after the same confirmation", async () => {
    const newer = recording({
      id: "00000000-0000-4000-8000-0000000000e1",
      title: null,
      started_at: null,
      too_new: true,
    });
    let list = [newer];
    recordings = () => listOf(list);
    deleteRecording = async (id) => {
      list = list.filter((r) => r.id !== id);
    };
    showPage();
    const user = userEvent.setup();
    const [row] = await allRows();
    await user.click(within(row).getByRole("button", { name: /Löschen/ }));

    const dialog = screen.getByRole("dialog", {
      name: "„Unbekannte Aufnahme“ löschen?",
    });
    expect(dialog).toHaveTextContent(
      "Aus den Originaldaten lässt sich die Anleitung danach nicht mehr neu erstellen.",
    );
    expect(dialog).toHaveTextContent(
      "Gibt es schon eine Anleitung im Ausgabeordner oder auf dem Server, bleibt sie erhalten.",
    );
    await user.click(within(dialog).getByRole("button", { name: "Löschen" }));
    expect(invoke).toHaveBeenCalledWith("delete_recording", {
      recordingId: newer.id,
    });
    expect(await screen.findByText("Noch keine Aufnahmen")).toBeInTheDocument();
  });

  it("asks Verwerfen for an unfinished recording, and Abbrechen deletes nothing", async () => {
    recordings = () => listOf([recording({ title: "Entwurf" })]);
    showPage();
    const user = userEvent.setup();
    const [row] = await allRows();
    const discard = within(row).getByRole("button", { name: /Verwerfen/ });
    await user.click(discard);

    const dialog = screen.getByRole("dialog", { name: "„Entwurf“ verwerfen?" });
    expect(dialog).toHaveTextContent(
      "Gibt es schon eine Anleitung im Ausgabeordner oder auf dem Server, bleibt sie erhalten.",
    );
    await user.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith(
      "delete_recording",
      expect.anything(),
    );
    expect(discard).toHaveFocus();
  });

  it("keeps the dialog open with the reason when the deletion is refused", async () => {
    recordings = () => listOf([recording({ title: "Entwurf" })]);
    deleteRecording = async () => {
      throw "Die Aufnahme läuft noch.";
    };
    showPage();
    const user = userEvent.setup();
    const [row] = await allRows();
    await user.click(within(row).getByRole("button", { name: /Verwerfen/ }));
    const dialog = screen.getByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Verwerfen" }));

    expect(await within(dialog).findByRole("alert")).toHaveTextContent(
      "Die Aufnahme läuft noch.",
    );
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it.each([
    ["Die Aufnahme läuft noch.", "Die Aufnahme läuft noch."],
    [
      "Die Anleitung wird gerade erzeugt.",
      "Die Anleitung wird gerade erzeugt.",
    ],
    [
      "Die Aufnahme ist gerade zur Prüfung geöffnet.",
      "Die Aufnahme ist gerade zur Prüfung geöffnet.",
    ],
    [
      "No data folder: unknown path",
      "Die Aufnahme konnte nicht gelöscht werden.",
    ],
    [
      "Die Aufnahme konnte nicht gelöscht werden: Zugriff verweigert (os error 5)",
      "Die Aufnahme konnte nicht gelöscht werden.",
    ],
  ])(
    "words the refusal %j in German and logs the raw text only",
    async (raw, shown) => {
      const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
      try {
        recordings = () => listOf([recording({ title: "Entwurf" })]);
        deleteRecording = async () => {
          throw raw;
        };
        showPage();
        const user = userEvent.setup();
        const [row] = await allRows();
        await user.click(
          within(row).getByRole("button", { name: /Verwerfen/ }),
        );
        const dialog = screen.getByRole("dialog");
        await user.click(
          within(dialog).getByRole("button", { name: "Verwerfen" }),
        );

        const alert = await within(dialog).findByRole("alert");
        expect(alert.textContent).toBe(shown);
        // The user can cancel again, or try once more.
        expect(
          within(dialog).getByRole("button", { name: "Abbrechen" }),
        ).toBeEnabled();
        expect(warn).toHaveBeenCalledWith("Aufnahme nicht gelöscht:", raw);
      } finally {
        warn.mockRestore();
      }
    },
  );

  it("updates while it is open: a job finishing and a recording deleted elsewhere", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      recordings = () =>
        listOf([
          recording({ id: "a", title: "Läuft", state: "processing" }),
          recording({ id: "b", title: "Alt" }),
        ]);
      showPage();
      // On top and in the list.
      expect(await screen.findAllByText("in Bearbeitung")).toHaveLength(2);

      recordings = () =>
        listOf([
          recording({
            id: "a",
            title: "Läuft",
            state: "done",
            generated: true,
          }),
        ]);
      await act(async () => {
        vi.advanceTimersByTime(5_000);
      });
      expect(await screen.findByText("fertig")).toBeInTheDocument();
      expect(screen.queryByText("in Bearbeitung")).not.toBeInTheDocument();
      expect(screen.queryByText("Alt")).not.toBeInTheDocument();
      expect(
        screen.queryByRole("region", { name: "An den Server gesendet" }),
      ).not.toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("shows an empty state without recordings", async () => {
    showPage();
    expect(await screen.findByText("Noch keine Aufnahmen")).toBeInTheDocument();
  });

  it("offers to try again when the list cannot be read", async () => {
    let fail = true;
    recordings = () => {
      if (fail) throw new Error("disk");
      return listOf([recording({ title: "Wieder da" })]);
    };
    showPage();
    const retry = await screen.findByRole("button", {
      name: "Erneut versuchen",
    });
    fail = false;
    await userEvent.setup().click(retry);
    expect(await screen.findByText("Wieder da")).toBeInTheDocument();
  });
});
