import { Fragment, type KeyboardEvent, type ReactNode, useRef } from "react";
import { useTranslation } from "../../hooks/useTranslation";
import type { TranslationKey } from "../../i18n";
import { type SettingsSection, VIEW_SECTIONS } from "../../lib/settingsWindow";
import { RECORDINGS_ICON } from "../icons";
import { FOCUS } from "./controls";

const LABELS: Record<SettingsSection, TranslationKey> = {
  recordings: "settings.page_recordings",
  glossary: "settings.page_glossary",
  capture: "settings.page_capture",
  privacy: "settings.page_privacy",
  general: "settings.page_general",
  advanced: "settings.page_advanced",
};

// One stroke set: 24 grid, 1.75 stroke, round caps (DESIGN.md).
const ICONS: Record<SettingsSection, ReactNode> = {
  recordings: RECORDINGS_ICON,
  glossary: (
    <>
      <path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20" />
      <path d="m8 13 4-7 4 7M9.1 11h5.7" />
    </>
  ),
  capture: (
    <>
      <path d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3z" />
      <circle cx="12" cy="13" r="3" />
    </>
  ),
  privacy: (
    <path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z" />
  ),
  general: (
    <path d="M21 4h-7M10 4H3M21 12h-9M8 12H3M21 20h-5M12 20H3M14 2v4M8 10v4M16 18v4" />
  ),
  advanced: (
    <path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94z" />
  ),
};

export const tabId = (section: SettingsSection) => `settings-tab-${section}`;
export const panelId = "settings-panel";

/**
 * The sidebar: a vertical tab list. Arrow keys, Home and End move between the
 * pages and show them, across the divider; Tab leaves the list for the page.
 */
export function SettingsNav({
  sections,
  current,
  onSelect,
}: {
  sections: SettingsSection[];
  current: SettingsSection;
  onSelect: (section: SettingsSection) => void;
}) {
  const { t } = useTranslation();
  const refs = useRef<Partial<Record<SettingsSection, HTMLButtonElement>>>({});

  const onKeyDown = (e: KeyboardEvent) => {
    const at = sections.indexOf(current);
    const last = sections.length - 1;
    const to = {
      ArrowDown: at === last ? 0 : at + 1,
      ArrowUp: at === 0 ? last : at - 1,
      Home: 0,
      End: last,
    }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    onSelect(sections[to]);
    refs.current[sections[to]]?.focus();
  };

  return (
    <div
      role="tablist"
      aria-orientation="vertical"
      aria-label={t("settings.title")}
      className="flex flex-col gap-0.5"
      onKeyDown={onKeyDown}
    >
      {sections.map((section, i) => {
        const selected = section === current;
        // The divider goes after the last page that shows something.
        const divider =
          VIEW_SECTIONS.includes(section) &&
          !VIEW_SECTIONS.includes(sections[i + 1]);
        return (
          <Fragment key={section}>
            <button
              ref={(el) => {
                if (el) refs.current[section] = el;
              }}
              id={tabId(section)}
              type="button"
              role="tab"
              aria-selected={selected}
              aria-controls={panelId}
              tabIndex={selected ? 0 : -1}
              onClick={() => onSelect(section)}
              className={`flex h-9 items-center gap-2.5 rounded-row px-2.5 text-left text-sm transition-colors duration-150 ${FOCUS} ${
                selected
                  ? "bg-pane font-semibold text-ink shadow-pane"
                  : "font-medium text-ink-secondary hover:bg-hover"
              }`}
            >
              <svg
                aria-hidden="true"
                width="18"
                height="18"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.75"
                strokeLinecap="round"
                strokeLinejoin="round"
                className={selected ? "text-accent-ink" : "text-ink-muted"}
              >
                {ICONS[section]}
              </svg>
              {t(LABELS[section])}
            </button>
            {divider && (
              <div aria-hidden="true" className="mx-2.5 my-2 h-px bg-ink/10" />
            )}
          </Fragment>
        );
      })}
    </div>
  );
}
