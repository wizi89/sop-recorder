import { beforeEach, describe, expect, it, vi } from "vitest";
import { emitTo } from "@tauri-apps/api/event";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { openSettingsWindow } from "../lib/settingsWindow";

const getByLabel = vi.fn();

beforeEach(() => {
  localStorage.clear();
  Object.assign(WebviewWindow, { getByLabel });
  getByLabel.mockResolvedValue(null);
});

const created = () =>
  vi.mocked(WebviewWindow).mock.lastCall as unknown as [
    string,
    { url: string; theme: string },
  ];

describe("opening the settings window", () => {
  it("opens on the first settings page by default, in the user's mode", async () => {
    localStorage.setItem("cc-theme", "light");
    await openSettingsWindow();

    const [label, options] = created();
    expect(label).toBe("settings");
    expect(options.url).toBe("index.html?page=settings&section=capture");
    expect(options.theme).toBe("light");
  });

  it("opens on a given page", async () => {
    await openSettingsWindow("privacy");

    expect(created()[1].url).toBe("index.html?page=settings&section=privacy");
    expect(created()[1].theme).toBe("dark");
  });

  it("focuses an open window and shows the given page there", async () => {
    const setFocus = vi.fn();
    getByLabel.mockResolvedValue({ setFocus });

    await openSettingsWindow("general");

    expect(setFocus).toHaveBeenCalled();
    expect(emitTo).toHaveBeenCalledWith(
      "settings",
      "settings:show-section",
      "general",
    );
    expect(WebviewWindow).not.toHaveBeenCalled();
  });

  it("only focuses an open window when no page is given", async () => {
    const setFocus = vi.fn();
    getByLabel.mockResolvedValue({ setFocus });

    await openSettingsWindow();

    expect(setFocus).toHaveBeenCalled();
    expect(emitTo).not.toHaveBeenCalled();
  });
});
