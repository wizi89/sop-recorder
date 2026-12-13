import { emitTo } from "@tauri-apps/api/event";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { isDark } from "./theme";

/**
 * The pages of the settings window, in sidebar order. The pages that show
 * something (`VIEW_SECTIONS`) come first, above a divider, then the settings
 * pages. The recordings screen (`recordings`, #183) goes before `glossary`.
 */
export const SETTINGS_SECTIONS = [
  "glossary",
  "capture",
  "privacy",
  "general",
  "advanced",
] as const;
export type SettingsSection = (typeof SETTINGS_SECTIONS)[number];

/** The pages above the divider: they show something and save nothing, so
 *  they have no "Speichern"/"Abbrechen" footer. */
export const VIEW_SECTIONS: readonly SettingsSection[] = ["glossary"];

/** The page the window opens on when none is asked for: the first settings page. */
export const DEFAULT_SECTION: SettingsSection = "capture";

/** Sent to an open settings window to show a page. */
export const SHOW_SECTION_EVENT = "settings:show-section";

export function isSettingsSection(value: unknown): value is SettingsSection {
  return SETTINGS_SECTIONS.includes(value as SettingsSection);
}

/**
 * Open the settings window on `section`, or the first settings page when none
 * is given. An open window is focused; with a section it also switches to it,
 * without one it stays where the user left it.
 */
export async function openSettingsWindow(section?: SettingsSection) {
  const existing = await WebviewWindow.getByLabel("settings");
  if (existing) {
    await existing.setFocus();
    if (section) await emitTo("settings", SHOW_SECTION_EVENT, section);
    return;
  }

  new WebviewWindow("settings", {
    url: `index.html?page=settings&section=${section ?? DEFAULT_SECTION}`,
    title: "Einstellungen",
    width: 640,
    height: 540,
    resizable: false,
    center: true,
    decorations: true,
    // The title bar starts in the user's mode; theme.ts keeps it in step.
    theme: isDark() ? "dark" : "light",
  });
}
