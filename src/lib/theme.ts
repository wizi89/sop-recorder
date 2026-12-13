import {
  getThemePreference,
  setThemePreference,
} from "@cogniclone/brand/theme.js";

// The recorder is dark until the user picks light (owner decision 2026-12-07).
// The brand's own default follows the OS instead, so this module reads nothing
// but a "light" pick and only ever stores "light" or "dark" under the brand's
// key, `cc-theme`.

export function isDark(): boolean {
  return getThemePreference() !== "light";
}

function apply() {
  document.documentElement.dataset.theme = isDark() ? "dark" : "light";
}

export function setDark(dark: boolean) {
  setThemePreference(dark ? "dark" : "light");
  // theme.js falls back to the OS when storage is blocked; the pick still holds.
  document.documentElement.dataset.theme = dark ? "dark" : "light";
}

/** Apply the stored mode, and follow a change made in another window. */
export function initTheme() {
  apply();
  window.addEventListener("storage", (e) => {
    if (e.key === "cc-theme") apply();
  });
  window.addEventListener("focus", apply);
}
