import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ThemeSwitch } from "../components/ThemeSwitch";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { initTheme } from "../lib/theme";

const mode = () => document.documentElement.dataset.theme;

describe("light/dark switch", () => {
  beforeEach(() => {
    localStorage.clear();
    delete document.documentElement.dataset.theme;
  });

  it("starts dark when nothing was picked, whatever the OS says", () => {
    initTheme();
    expect(mode()).toBe("dark");
  });

  it("keeps a light pick across a restart", () => {
    localStorage.setItem("cc-theme", "light");
    initTheme();
    expect(mode()).toBe("light");
  });

  it("switches at once and stores the pick under the brand key", async () => {
    initTheme();
    render(<ThemeSwitch />);
    const toggle = screen.getByRole("switch", { name: "Dunkler Modus" });
    expect(toggle).toHaveAttribute("aria-checked", "true");

    await userEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-checked", "false");
    expect(mode()).toBe("light");
    expect(localStorage.getItem("cc-theme")).toBe("light");

    await userEvent.click(toggle);
    expect(mode()).toBe("dark");
    expect(localStorage.getItem("cc-theme")).toBe("dark");
  });

  it("follows a pick made in another window", () => {
    initTheme();
    localStorage.setItem("cc-theme", "light");
    window.dispatchEvent(new StorageEvent("storage", { key: "cc-theme" }));
    expect(mode()).toBe("light");
  });

  it("takes the window's title bar along", async () => {
    const setTheme = vi.fn(() => Promise.resolve());
    vi.mocked(getCurrentWindow).mockReturnValue({
      label: "settings",
      setTheme,
    } as never);
    initTheme();
    expect(setTheme).toHaveBeenLastCalledWith("dark");

    render(<ThemeSwitch />);
    await userEvent.click(
      screen.getByRole("switch", { name: "Dunkler Modus" }),
    );
    expect(setTheme).toHaveBeenLastCalledWith("light");
  });

  it("leaves the recording bar alone: it has no title bar", () => {
    const setTheme = vi.fn(() => Promise.resolve());
    vi.mocked(getCurrentWindow).mockReturnValue({
      label: "bar",
      setTheme,
    } as never);
    initTheme();
    expect(setTheme).not.toHaveBeenCalled();
  });
});
