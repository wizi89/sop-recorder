import {
  getThemePreference,
  setThemePreference,
} from "@cogniclone/brand/theme.js";
import { getCurrentWindow } from "@tauri-apps/api/window";

// The recorder is dark until the user picks light (owner decision 2026-12-07).
// The brand's own default follows the OS instead, so this module reads nothing
// but a "light" pick and only ever stores "light" or "dark" under the brand's
// key, `cc-theme`.

export function isDark(): boolean {
  return getThemePreference() !== "light";
}

/**
 * The native title bar follows the pick too. Windows start dark (the main
 * window from tauri.conf.json, settings from settingsWindow.ts with the pick),
 * so a light pick reaches the main window's title bar once this runs. The
 * recording bar has no title bar and no permission to change its theme.
 */
function syncTitleBar(dark: boolean) {
  try {
    const win = getCurrentWindow();
    if (win.label === "bar") return;
    void win.setTheme(dark ? "dark" : "light").catch(() => {});
  } catch {
    // Outside Tauri (tests, a plain browser) there is no window to theme.
  }
}

function show(dark: boolean) {
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  syncTitleBar(dark);
}

export function setDark(dark: boolean) {
  setThemePreference(dark ? "dark" : "light");
  // theme.js falls back to the OS when storage is blocked; the pick still holds.
  show(dark);
}

/** Apply the stored mode, and follow a change made in another window. */
export function initTheme() {
  const apply = () => show(isDark());
  apply();
  window.addEventListener("storage", (e) => {
    if (e.key === "cc-theme") apply();
  });
  window.addEventListener("focus", apply);
}
