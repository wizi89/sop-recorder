import { describe, it, expect, vi, beforeEach } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { SettingsPage } from "../components/SettingsPage";

const mockSettings = {
  output_dir: "C:\\docs\\workflows",
  logs_dir: "C:\\data\\logs",
  hide_from_screenshots: true,
  upload_target: null,
  skip_pii_check: false,
  error_reports: "ask",
};

let mockErrorReportsForcedOff = false;

const mockQuotaBasic = {
  count: 0,
  limit: 100,
  remaining: 100,
  features: { advanced_settings: false },
  generation_settings: {
    pipeline_versions: [1, 2],
    models: ["azure/gpt-4.1"],
    default_model: "azure/gpt-4.1",
  },
};

const mockQuotaAdvanced = {
  ...mockQuotaBasic,
  features: { advanced_settings: true },
};

let mockQuota = mockQuotaBasic;

const piiToggle = () =>
  screen.getByRole("switch", { name: "PII-Prüfung überspringen" });

beforeEach(() => {
  mockQuota = mockQuotaBasic;
  mockErrorReportsForcedOff = false;
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "get_settings") return { ...mockSettings };
    if (cmd === "save_settings") return;
    if (cmd === "get_quota") return mockQuota;
    if (cmd === "are_error_reports_forced_off")
      return mockErrorReportsForcedOff;
    return;
  });
});

describe("SettingsPage", () => {
  it("renders PII toggle", async () => {
    render(<SettingsPage isDev={false} section="privacy" />);
    await waitFor(() => {
      expect(screen.getByText(/pii/i)).toBeInTheDocument();
    });
  });

  it("shows confirmation modal when disabling PII check", async () => {
    render(<SettingsPage isDev={false} section="privacy" />);
    const user = userEvent.setup();

    // Wait for settings to load
    await waitFor(() => {
      expect(screen.getByText(/pii/i)).toBeInTheDocument();
    });

    await user.click(piiToggle());

    // Confirmation modal should appear
    expect(
      screen.getByText(/sicherheitsprüfung deaktivieren\?/i),
    ).toBeInTheDocument();
    expect(screen.getByText(/verstanden, deaktivieren/i)).toBeInTheDocument();
    // Two "Abbrechen" buttons: settings cancel + modal cancel
    expect(screen.getAllByText("Abbrechen")).toHaveLength(2);
  });

  it("does not disable PII check when cancelled", async () => {
    render(<SettingsPage isDev={false} section="privacy" />);
    const user = userEvent.setup();

    await waitFor(() => {
      expect(screen.getByText(/pii/i)).toBeInTheDocument();
    });

    await user.click(piiToggle());

    // Click the modal cancel button (the smaller one inside the modal)
    const cancelButtons = screen.getAllByText("Abbrechen");
    const modalCancel = cancelButtons.find((btn) =>
      btn.className.includes("py-2 text-xs"),
    )!;
    await user.click(modalCancel);

    // Modal should close
    expect(
      screen.queryByText(/sicherheitsprüfung deaktivieren\?/i),
    ).not.toBeInTheDocument();
  });

  it("disables PII check when confirmed", async () => {
    render(<SettingsPage isDev={false} section="privacy" />);
    const user = userEvent.setup();

    await waitFor(() => {
      expect(screen.getByText(/pii/i)).toBeInTheDocument();
    });

    await user.click(piiToggle());

    // Click confirm
    await user.click(screen.getByText(/verstanden, deaktivieren/i));

    // Modal should close
    expect(
      screen.queryByText(/sicherheitsprüfung deaktivieren\?/i),
    ).not.toBeInTheDocument();
  });

  it("does not show confirmation when re-enabling PII check", async () => {
    // Start with PII check disabled
    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === "get_settings")
        return { ...mockSettings, skip_pii_check: true };
      if (cmd === "save_settings") return;
      return;
    });

    render(<SettingsPage isDev={false} section="privacy" />);
    const user = userEvent.setup();

    await waitFor(() => {
      expect(screen.getByText(/pii/i)).toBeInTheDocument();
    });

    await user.click(piiToggle());

    // No confirmation modal should appear
    expect(
      screen.queryByText(/sicherheitsprüfung deaktivieren\?/i),
    ).not.toBeInTheDocument();
  });

  it("shows legal links in confirmation modal", async () => {
    render(<SettingsPage isDev={false} section="privacy" />);
    const user = userEvent.setup();

    await waitFor(() => {
      expect(screen.getByText(/pii/i)).toBeInTheDocument();
    });

    await user.click(piiToggle());

    expect(screen.getByText("Impressum")).toBeInTheDocument();
    // The page is called "Datenschutz" too; the link is the button.
    expect(
      screen.getByRole("button", { name: "Datenschutz" }),
    ).toBeInTheDocument();
    expect(screen.getByText("AGB")).toBeInTheDocument();
  });

  it("shows all disclaimer bullet points in confirmation modal", async () => {
    render(<SettingsPage isDev={false} section="privacy" />);
    const user = userEvent.setup();

    await waitFor(() => {
      expect(screen.getByText(/pii/i)).toBeInTheDocument();
    });

    await user.click(piiToggle());

    expect(screen.getByText(/namen, e-mail-adressen/i)).toBeInTheDocument();
    expect(
      screen.getByText(/passwörtern oder api-schlüsseln/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/vertraulicher unternehmensinhalte/i),
    ).toBeInTheDocument();
  });

  it("hides upload target for orgs without advanced_settings, also in a dev build", async () => {
    mockQuota = mockQuotaBasic;
    render(<SettingsPage isDev={true} section="advanced" />);

    // The page is there in a dev build (its failure triggers), the three
    // settings are not.
    expect(
      await screen.findByRole("heading", { name: "Erweitert" }),
    ).toBeInTheDocument();
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_quota"));
    expect(screen.queryByText(/hochladen an/i)).not.toBeInTheDocument();
    expect(screen.queryByText("Pipeline-Version")).not.toBeInTheDocument();
    expect(screen.queryByText("KI-Modell")).not.toBeInTheDocument();
  });

  it("shows Local, Staging, Production for advanced org in dev build", async () => {
    mockQuota = mockQuotaAdvanced;
    render(<SettingsPage isDev={true} section="advanced" />);

    await waitFor(() => {
      expect(screen.getByText(/hochladen an/i)).toBeInTheDocument();
    });

    expect(screen.getByRole("option", { name: "Local" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Staging" })).toBeInTheDocument();
    expect(
      screen.getByRole("option", { name: "Production" }),
    ).toBeInTheDocument();
  });

  it("shows only Staging and Production for advanced org in release build", async () => {
    mockQuota = mockQuotaAdvanced;
    render(<SettingsPage isDev={false} section="advanced" />);

    await waitFor(() => {
      expect(screen.getByText(/hochladen an/i)).toBeInTheDocument();
    });

    expect(
      screen.queryByRole("option", { name: "Local" }),
    ).not.toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Staging" })).toBeInTheDocument();
    expect(
      screen.getByRole("option", { name: "Production" }),
    ).toBeInTheDocument();
  });
});

describe("SettingsPage error reports (design D1)", () => {
  it("saves the chosen mode", async () => {
    render(<SettingsPage isDev={false} section="privacy" />);
    const user = userEvent.setup();

    const select = await screen.findByLabelText("Fehlerberichte");
    expect(select).toHaveValue("ask");

    await user.selectOptions(select, "always");
    await user.click(screen.getByRole("button", { name: "Speichern" }));

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith(
        "save_settings",
        expect.objectContaining({
          settings: expect.objectContaining({ error_reports: "always" }),
        }),
      );
    });
  });

  it("renders disabled with the organisation note under the override", async () => {
    mockErrorReportsForcedOff = true;
    render(<SettingsPage isDev={false} section="privacy" />);

    const select = await screen.findByLabelText("Fehlerberichte");
    await waitFor(() => expect(select).toBeDisabled());
    expect(select).toHaveValue("never");
    expect(
      screen.getByText("Von Ihrer Organisation deaktiviert"),
    ).toBeInTheDocument();
  });
});

describe("SettingsPage sidebar", () => {
  const tabNames = () =>
    screen.getAllByRole("tab").map((tab) => tab.textContent);

  it("lists the pages in order and puts each setting on its page", async () => {
    mockQuota = mockQuotaAdvanced;
    render(<SettingsPage isDev={false} />);
    const user = userEvent.setup();

    await screen.findByRole("tab", { name: "Erweitert" });
    expect(tabNames()).toEqual([
      "Aufnahmen",
      "Wörterbuch",
      "Aufnahme",
      "Datenschutz",
      "Allgemein",
      "Erweitert",
    ]);

    const pages: Record<string, string[]> = {
      Aufnahmen: [],
      Wörterbuch: [],
      Aufnahme: [
        "Aufnahmebereich",
        "Passwortfelder schwärzen",
        "In Screenshots ausblenden",
      ],
      Datenschutz: ["PII-Prüfung überspringen", "Fehlerberichte"],
      Allgemein: [
        "Anleitungsverzeichnis",
        "Dunkler Modus",
        "Beta-Versionen erhalten",
        "Protokollverzeichnis",
      ],
      Erweitert: ["Pipeline-Version", "KI-Modell", "Hochladen an"],
    };
    const all = Object.values(pages).flat();
    for (const [page, labels] of Object.entries(pages)) {
      await user.click(screen.getByRole("tab", { name: page }));
      expect(screen.getByRole("tab", { name: page })).toHaveAttribute(
        "aria-selected",
        "true",
      );
      expect(screen.getByRole("heading", { name: page })).toBeInTheDocument();
      for (const label of all) {
        if (labels.includes(label)) {
          expect(screen.getByLabelText(label)).toBeInTheDocument();
        } else {
          expect(screen.queryByLabelText(label)).not.toBeInTheDocument();
        }
      }
    }
  });

  it("leaves Erweitert out of a release build for an org without advanced_settings", async () => {
    mockQuota = mockQuotaBasic;
    render(<SettingsPage isDev={false} />);

    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_quota"));
    await screen.findByRole("button", { name: "Speichern" });
    expect(tabNames()).toEqual([
      "Aufnahmen",
      "Wörterbuch",
      "Aufnahme",
      "Datenschutz",
      "Allgemein",
    ]);
  });

  it("shows Erweitert in a dev build for any org", async () => {
    mockQuota = mockQuotaBasic;
    render(<SettingsPage isDev={true} />);

    expect(
      await screen.findByRole("tab", { name: "Erweitert" }),
    ).toBeInTheDocument();
  });

  it("opens on the page it is given", async () => {
    render(<SettingsPage isDev={false} section="general" />);

    expect(
      await screen.findByRole("heading", { name: "Allgemein" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Allgemein" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    expect(screen.getByLabelText("Anleitungsverzeichnis")).toBeInTheDocument();
  });

  it("shows the first page when asked for Erweitert where it does not exist", async () => {
    mockQuota = mockQuotaBasic;
    render(<SettingsPage isDev={false} section="advanced" />);

    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_quota"));
    expect(
      await screen.findByRole("heading", { name: "Aufnahme" }),
    ).toBeInTheDocument();
  });

  it("switches page when an open window is asked to show one", async () => {
    const { listen } = await import("@tauri-apps/api/event");
    let show: ((e: { payload: string }) => void) | undefined;
    vi.mocked(listen).mockImplementation(async (event, handler) => {
      if (event === "settings:show-section") {
        show = handler as unknown as typeof show;
      }
      return () => {};
    });
    render(<SettingsPage isDev={false} />);
    await screen.findByRole("heading", { name: "Aufnahme" });

    act(() => show?.({ payload: "privacy" }));
    expect(
      await screen.findByRole("heading", { name: "Datenschutz" }),
    ).toBeInTheDocument();

    // Anything that is not a page is ignored.
    act(() => show?.({ payload: "nonsense" }));
    expect(screen.getByRole("heading", { name: "Datenschutz" })).toBeVisible();
  });

  it("moves between pages with the arrow keys, Home and End", async () => {
    render(<SettingsPage isDev={false} />);
    const user = userEvent.setup();
    await screen.findByRole("heading", { name: "Aufnahme" });

    await user.tab();
    expect(screen.getByRole("tab", { name: "Aufnahme" })).toHaveFocus();

    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("tab", { name: "Datenschutz" })).toHaveFocus();
    expect(screen.getByRole("heading", { name: "Datenschutz" })).toBeVisible();

    await user.keyboard("{End}");
    expect(screen.getByRole("tab", { name: "Allgemein" })).toHaveFocus();

    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("tab", { name: "Aufnahmen" })).toHaveFocus();

    await user.keyboard("{ArrowUp}");
    expect(screen.getByRole("tab", { name: "Allgemein" })).toHaveFocus();

    await user.keyboard("{Home}");
    expect(screen.getByRole("tab", { name: "Aufnahmen" })).toHaveFocus();
    expect(screen.getByRole("heading", { name: "Aufnahmen" })).toBeVisible();
  });

  it("keeps a change made on one page when saving from another", async () => {
    render(<SettingsPage isDev={false} />);
    const user = userEvent.setup();

    await user.click(
      await screen.findByRole("switch", { name: "In Screenshots ausblenden" }),
    );
    await user.click(screen.getByRole("tab", { name: "Allgemein" }));
    await user.click(
      screen.getByRole("switch", { name: "Beta-Versionen erhalten" }),
    );
    await user.click(screen.getByRole("button", { name: "Speichern" }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        "save_settings",
        expect.objectContaining({
          settings: expect.objectContaining({
            hide_from_screenshots: false,
            beta_updates: true,
          }),
        }),
      ),
    );
  });
});

describe("SettingsPage upload target switch", () => {
  it("signs the user out when the upload target changes", async () => {
    mockQuota = mockQuotaAdvanced;
    const { emit } = await import("@tauri-apps/api/event");
    render(<SettingsPage isDev={false} section="advanced" />);
    const user = userEvent.setup();

    await user.selectOptions(
      await screen.findByLabelText("Hochladen an"),
      "Staging",
    );
    await user.click(screen.getByRole("button", { name: "Speichern" }));

    await waitFor(() => expect(invoke).toHaveBeenCalledWith("logout"));
    expect(emit).toHaveBeenCalledWith("auth:session_expired");
  });

  it("keeps the session when the upload target stays", async () => {
    mockQuota = mockQuotaAdvanced;
    const { emit } = await import("@tauri-apps/api/event");
    render(<SettingsPage isDev={false} section="advanced" />);
    const user = userEvent.setup();

    await screen.findByLabelText("Hochladen an");
    await user.click(screen.getByRole("button", { name: "Speichern" }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("save_settings", expect.anything()),
    );
    expect(invoke).not.toHaveBeenCalledWith("logout");
    expect(emit).not.toHaveBeenCalled();
  });
});
