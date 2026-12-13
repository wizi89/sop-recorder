import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { SettingsPage } from "../components/SettingsPage";

const TERMS = [
  { id: "a1", term: "DeFi" },
  { id: "a2", term: "Muster Portal" },
];

let glossary: () => Promise<unknown>;

beforeEach(() => {
  glossary = async () => ({ terms: TERMS, can_edit: false });
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "get_settings")
      return { output_dir: "", logs_dir: "", hide_from_screenshots: true };
    if (cmd === "get_quota")
      return { count: 0, limit: 10, remaining: 10, features: {} };
    if (cmd === "are_error_reports_forced_off") return false;
    if (cmd === "get_webapp_url") return "https://app.example.test";
    if (cmd === "get_org_glossary") return glossary();
    return;
  });
});

const showGlossary = () =>
  render(<SettingsPage isDev={false} section="glossary" />);

describe("the Wörterbuch page", () => {
  it("lists the org's terms for a member, without the edit hint", async () => {
    showGlossary();

    const list = await screen.findByRole("list", { name: "Begriffe" });
    expect(
      within(list)
        .getAllByRole("listitem")
        .map((li) => li.textContent),
    ).toEqual(["DeFi", "Muster Portal"]);
    expect(screen.getByText("2 Begriffe")).toBeInTheDocument();
    expect(screen.queryByText(/in der Web-App hinzu/)).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /In der Web-App öffnen/ }),
    ).not.toBeInTheDocument();
  });

  it("shows whoever may edit where terms are added, with a link to the web app's tab", async () => {
    glossary = async () => ({ terms: TERMS, can_edit: true });
    showGlossary();

    expect(
      await screen.findByText(
        "Begriffe fügst du in der Web-App hinzu, unter Einstellungen → Wörterbuch.",
      ),
    ).toBeInTheDocument();
    await userEvent
      .setup()
      .click(screen.getByRole("button", { name: /In der Web-App öffnen/ }));

    expect(openUrl).toHaveBeenCalledWith(
      "https://app.example.test/account?tab=woerterbuch",
    );
    expect(screen.getByRole("list", { name: "Begriffe" })).toBeInTheDocument();
  });

  it("shows an empty state for an org without terms", async () => {
    glossary = async () => ({ terms: [], can_edit: false });
    showGlossary();

    expect(await screen.findByText("Noch keine Begriffe")).toBeInTheDocument();
    expect(screen.queryByRole("list")).not.toBeInTheDocument();
  });

  it("says neutrally that the Wörterbuch is not available on a server without it", async () => {
    glossary = async () => null;
    showGlossary();

    expect(await screen.findByText("Noch nicht verfügbar")).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Erneut versuchen" }),
    ).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("offers a retry when the glossary could not be loaded, and loads it then", async () => {
    glossary = async () => {
      throw "Glossary fetch failed: error sending request";
    };
    showGlossary();

    const retry = await screen.findByRole("button", {
      name: "Erneut versuchen",
    });
    expect(screen.getByText("Wörterbuch nicht geladen")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    glossary = async () => ({ terms: TERMS, can_edit: false });
    await userEvent.setup().click(retry);

    expect(
      await screen.findByRole("list", { name: "Begriffe" }),
    ).toBeInTheDocument();
  });

  it("says it is loading until the glossary arrives", async () => {
    glossary = () => new Promise(() => {});
    showGlossary();

    expect(
      await screen.findByText("Wörterbuch wird geladen..."),
    ).toBeInTheDocument();
  });
});

describe("the sidebar with the Wörterbuch", () => {
  it("still opens on Aufnahme, without loading the glossary", async () => {
    render(<SettingsPage isDev={false} />);

    expect(
      await screen.findByRole("tab", { name: "Aufnahme" }),
    ).toHaveAttribute("aria-selected", "true");
    expect(invoke).not.toHaveBeenCalledWith("get_org_glossary");
  });

  it("moves across the divider with the arrow keys", async () => {
    render(<SettingsPage isDev={false} />);
    const user = userEvent.setup();

    await user.click(await screen.findByRole("tab", { name: "Aufnahme" }));
    await user.keyboard("{ArrowUp}");

    expect(screen.getByRole("tab", { name: "Wörterbuch" })).toHaveFocus();
    expect(
      await screen.findByRole("heading", { name: "Wörterbuch" }),
    ).toBeInTheDocument();
  });

  it("has no Speichern/Abbrechen on the Wörterbuch, and keeps changes made on a settings page", async () => {
    render(<SettingsPage isDev={false} />);
    const user = userEvent.setup();

    const hide = await screen.findByRole("switch", {
      name: "In Screenshots ausblenden",
    });
    await waitFor(() => expect(hide).toBeEnabled());
    await user.click(hide);
    await user.click(screen.getByRole("tab", { name: "Wörterbuch" }));
    await screen.findByRole("list", { name: "Begriffe" });
    expect(
      screen.queryByRole("button", { name: "Speichern" }),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Abbrechen" }),
    ).not.toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Aufnahme" }));
    expect(
      screen.getByRole("switch", { name: "In Screenshots ausblenden" }),
    ).toHaveAttribute("aria-checked", "false");
    await user.click(screen.getByRole("button", { name: "Speichern" }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        "save_settings",
        expect.objectContaining({
          settings: expect.objectContaining({ hide_from_screenshots: false }),
        }),
      ),
    );
  });
});
