import type { Dispatch, SetStateAction } from "react";
import { useTranslation } from "../../hooks/useTranslation";
import type { AppSettings, ErrorReportMode } from "../../lib/tauri";
import { Panel, Row, SELECT, Switch } from "./controls";

/** "Datenschutz": the PII check and error reports (design D1). */
export function PrivacyPage({
  settings,
  setSettings,
  loaded,
  errorReportsForcedOff,
  onPiiToggle,
}: {
  settings: AppSettings;
  setSettings: Dispatch<SetStateAction<AppSettings>>;
  loaded: boolean;
  /** An installation can switch error reports off for everyone (design D1). */
  errorReportsForcedOff: boolean;
  /** Switching the check off asks first; that dialog lives with the form. */
  onPiiToggle: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Panel>
      <Row
        label={t("settings.skip_pii_check")}
        htmlFor="skip-pii-check"
        control={
          <Switch
            id="skip-pii-check"
            checked={settings.skip_pii_check}
            disabled={!loaded}
            onChange={onPiiToggle}
          />
        }
      />
      {/* The control then shows the forced mode but cannot be changed, and
          says who decided: a disabled control with no explanation reads as a
          bug. */}
      <Row
        label={t("settings.error_reports")}
        htmlFor="error-reports-mode"
        hintId="error-reports-hint"
        hint={
          errorReportsForcedOff
            ? t("settings.error_reports_disabled_by_org")
            : t("settings.error_reports_hint")
        }
        control={
          <select
            id="error-reports-mode"
            aria-describedby="error-reports-hint"
            value={errorReportsForcedOff ? "never" : settings.error_reports}
            disabled={errorReportsForcedOff || !loaded}
            onChange={(e) =>
              setSettings((s) => ({
                ...s,
                error_reports: e.target.value as ErrorReportMode,
              }))
            }
            className={`${SELECT} ${errorReportsForcedOff ? "cursor-not-allowed" : "cursor-pointer"}`}
          >
            <option value="ask">{t("settings.error_reports_ask")}</option>
            <option value="always">{t("settings.error_reports_always")}</option>
            <option value="never">{t("settings.error_reports_never")}</option>
          </select>
        }
      />
    </Panel>
  );
}
