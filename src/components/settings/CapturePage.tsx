import type { Dispatch, SetStateAction } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useTranslation } from "../../hooks/useTranslation";
import type { AppSettings } from "../../lib/tauri";
import { FOCUS, Hint, Panel, Row, SELECT, Switch } from "./controls";

// macOS keeps monitor capture without masking in this version
// (privacy-capture D10). WKWebView reports "Macintosh"; WebView2 never does.
const IS_MAC = navigator.userAgent.includes("Mac");

/** The full privacy text (review-redaction D7). */
export const PRIVACY_URL =
  "https://github.com/wizi89/sop-recorder/blob/main/docs/PRIVACY.md";

/**
 * "Aufnahme": capture area, password masking (privacy-capture D8, D10) and
 * hiding the recorder from screenshots. They apply from the next recording:
 * the running one keeps what it started with.
 */
export function CapturePage({
  settings,
  setSettings,
  loaded,
}: {
  settings: AppSettings;
  setSettings: Dispatch<SetStateAction<AppSettings>>;
  loaded: boolean;
}) {
  const { t } = useTranslation();
  return (
    <>
      <Panel>
        <Row
          label={t("settings.capture_area")}
          htmlFor="capture-mode"
          hintId="capture-mode-hint"
          hint={
            IS_MAC
              ? t("settings.capture_mac_note")
              : settings.capture_mode === "monitor"
                ? t("settings.capture_monitor_warning")
                : t("settings.capture_active_window_hint")
          }
          control={
            <select
              id="capture-mode"
              aria-describedby="capture-mode-hint"
              value={IS_MAC ? "monitor" : settings.capture_mode}
              disabled={!loaded || IS_MAC}
              onChange={(e) =>
                setSettings((s) => ({
                  ...s,
                  capture_mode: e.target.value as AppSettings["capture_mode"],
                }))
              }
              className={SELECT}
            >
              {!IS_MAC && (
                <option value="active_window">
                  {t("settings.capture_active_window")}
                </option>
              )}
              <option value="monitor">{t("settings.capture_monitor")}</option>
            </select>
          }
        />
        {!IS_MAC && (
          <Row
            label={t("settings.mask_passwords")}
            htmlFor="mask-passwords"
            hintId="mask-passwords-hint"
            hint={
              settings.mask_passwords
                ? undefined
                : t("settings.mask_passwords_off")
            }
            control={
              <Switch
                id="mask-passwords"
                checked={settings.mask_passwords}
                disabled={!loaded}
                describedBy={
                  settings.mask_passwords ? undefined : "mask-passwords-hint"
                }
                onChange={() =>
                  setSettings((s) => ({
                    ...s,
                    mask_passwords: !s.mask_passwords,
                  }))
                }
              />
            }
          />
        )}
        <Row
          label={t("settings.hide_screenshots")}
          htmlFor="hide-from-screenshots"
          control={
            <Switch
              id="hide-from-screenshots"
              checked={settings.hide_from_screenshots}
              disabled={!loaded}
              onChange={() =>
                setSettings((s) => ({
                  ...s,
                  hide_from_screenshots: !s.hide_from_screenshots,
                }))
              }
            />
          }
        />
      </Panel>
      <div className="mt-3 px-4">
        <Hint>
          {t("settings.privacy_summary")} {t("settings.privacy_retention")}{" "}
          <button
            type="button"
            onClick={() => void openUrl(PRIVACY_URL)}
            className={`cursor-pointer rounded-chip border-none bg-transparent p-0 font-semibold text-accent-ink hover:underline ${FOCUS}`}
            style={{ fontSize: "inherit" }}
          >
            {t("settings.privacy_link")}
          </button>
        </Hint>
      </div>
    </>
  );
}
