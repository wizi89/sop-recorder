import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getVersion } from "@tauri-apps/api/app";
import { emit, listen } from "@tauri-apps/api/event";
import { useTranslation } from "../hooks/useTranslation";
import type { TranslationKey } from "../i18n";
import {
  getSettings,
  saveSettings,
  getQuota,
  logout,
  areErrorReportsForcedOff,
  setErrorReportPhase,
  type AppSettings,
  type GenerationSettings,
} from "../lib/tauri";
import { safeUnlisten } from "../lib/safeUnlisten";
import {
  DEFAULT_SECTION,
  SETTINGS_SECTIONS,
  SHOW_SECTION_EVENT,
  VIEW_SECTIONS,
  isSettingsSection,
  type SettingsSection,
} from "../lib/settingsWindow";
import { PiiConfirmModal } from "./PiiConfirmModal";
import {
  AdvancedPage,
  FALLBACK_GENERATION_SETTINGS,
} from "./settings/AdvancedPage";
import { CapturePage } from "./settings/CapturePage";
import { FOCUS } from "./settings/controls";
import { GeneralPage } from "./settings/GeneralPage";
import { GlossaryPage } from "./settings/GlossaryPage";
import { PrivacyPage } from "./settings/PrivacyPage";
import { RecordingsPage } from "./settings/RecordingsPage";
import { SettingsNav, panelId, tabId } from "./settings/SettingsNav";

interface SettingsPageProps {
  isDev: boolean;
  /** The page the window opens on; the first settings page when absent. */
  section?: SettingsSection;
}

const TITLES: Record<SettingsSection, TranslationKey> = {
  recordings: "settings.page_recordings",
  glossary: "settings.page_glossary",
  capture: "settings.page_capture",
  privacy: "settings.page_privacy",
  general: "settings.page_general",
  advanced: "settings.page_advanced",
};

/**
 * The settings window: a sidebar of pages over one form. Every page edits the
 * same settings, and "Speichern" saves them all at once, so moving between
 * pages loses nothing.
 */
export function SettingsPage({ isDev, section }: SettingsPageProps) {
  const { t } = useTranslation();
  const [current, setCurrent] = useState<SettingsSection>(
    section ?? DEFAULT_SECTION,
  );
  const [settings, setSettings] = useState<AppSettings>({
    output_dir: "",
    logs_dir: "",
    hide_from_screenshots: true,
    upload_target: null,
    skip_pii_check: false,
    pipeline_version: 1,
    generation_model: "azure/gpt-5.4",
    error_reports: "ask",
    beta_updates: false,
    capture_mode: "active_window",
    mask_passwords: true,
  });
  // Until the stored settings arrive, the form shows defaults the user must not
  // be able to act on: the load used to replace the whole form state when it
  // resolved, so a toggle flipped before then was silently reverted and the
  // save wrote the old value. That is the "first save does not stick" report
  // from 2026-09-03 -- made reachable by `get_settings` waiting on the macOS
  // keychain, which after a reinstall can take seconds.
  const [loaded, setLoaded] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [showPiiConfirm, setShowPiiConfirm] = useState(false);
  const [errorReportsForcedOff, setErrorReportsForcedOff] = useState(false);
  const [advancedSettings, setAdvancedSettings] = useState(false);
  const [version, setVersion] = useState<string | null>(null);
  const [generationSettings, setGenerationSettings] =
    useState<GenerationSettings>(FALLBACK_GENERATION_SETTINGS);
  // Track the upload_target loaded from disk so we can detect a backend
  // switch on save. A switch invalidates the current session (tokens are
  // backend-bound), so the user has to log in again.
  const [initialUploadTarget, setInitialUploadTarget] = useState<string | null>(
    null,
  );

  // "Erweitert" is there where its settings are: dev builds (the failure
  // triggers) and orgs flagged with `advanced_settings`.
  const sections = SETTINGS_SECTIONS.filter(
    (s) => s !== "advanced" || isDev || advancedSettings,
  );
  // A page asked for before the quota said it exists shows once it does; until
  // then, and when it never does, the first settings page stands in.
  const shown = sections.includes(current) ? current : DEFAULT_SECTION;
  // A page that only shows something has nothing to save: no footer there. The
  // form state lives here, so changes on the settings pages survive the visit.
  const saves = !VIEW_SECTIONS.includes(shown);

  // This window is on top of whatever the main window shows, so while it is
  // open it is what the user is doing. The main window reclaims the phase when
  // it regains focus; nothing here has to undo it, which is just as well since
  // an unmount is not guaranteed when a window closes.
  useEffect(() => {
    void setErrorReportPhase("settings");
  }, []);

  // An open window asked to show a page (the start-screen hint, #183).
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void listen<string>(SHOW_SECTION_EVENT, (e) => {
      if (isSettingsSection(e.payload)) setCurrent(e.payload);
    }).then((fn) => {
      if (cancelled) safeUnlisten(fn);
      else unlisten = fn;
    });
    return () => {
      cancelled = true;
      if (unlisten) safeUnlisten(unlisten);
      unlisten = undefined;
    };
  }, []);

  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch(() => {});
    getSettings()
      .then((s) => {
        setSettings(s);
        setInitialUploadTarget(s.upload_target);
      })
      .catch((e) => {
        console.error("Failed to load settings:", e);
      })
      // Enabled either way. A form that stays disabled after a failed load is
      // a window the user cannot close by saving, and the values on screen are
      // then the defaults -- which is worth letting them correct.
      .finally(() => setLoaded(true));
    areErrorReportsForcedOff()
      .then(setErrorReportsForcedOff)
      .catch(() => {});
    getQuota()
      .then((q) => {
        setAdvancedSettings(q.features?.advanced_settings ?? false);
        if (q.generation_settings?.models?.length) {
          setGenerationSettings(q.generation_settings);
          setSettings((s) => {
            if (q.generation_settings!.models.includes(s.generation_model)) {
              return s;
            }
            return {
              ...s,
              generation_model:
                q.generation_settings!.default_model ||
                q.generation_settings!.models[0],
            };
          });
        }
      })
      .catch(() => {});
  }, []);

  const handleSave = async () => {
    setSaveError(null);
    try {
      await saveSettings(settings);
      // Backend switch invalidates the current session token. Log out
      // and tell the main window so it bounces to the login screen
      // instead of letting the next request 401 silently.
      if (settings.upload_target !== initialUploadTarget) {
        try {
          await logout();
        } catch (e) {
          console.warn("Logout after backend switch failed:", e);
        }
        await emit("auth:session_expired");
      }
      await getCurrentWindow().close();
    } catch (e) {
      // The window stays open. Closing it on a failed save is what made a lost
      // write indistinguishable from a successful one.
      console.error("Failed to save settings:", e);
      setSaveError(String(e));
    }
  };

  const handlePiiToggle = () => {
    if (!settings.skip_pii_check) {
      // Turning PII check OFF -> show confirmation
      setShowPiiConfirm(true);
    } else {
      // Turning PII check back ON -> no confirmation needed
      setSettings((s) => ({ ...s, skip_pii_check: false }));
    }
  };

  const page = { settings, setSettings, loaded };

  return (
    <div className="flex h-screen bg-ground">
      <div className="w-44 shrink-0 px-2 pt-3 pb-2">
        <SettingsNav
          sections={sections}
          current={shown}
          onSelect={setCurrent}
        />
      </div>

      <div className="flex min-w-0 flex-1 py-2 pr-2">
        <div className="flex min-h-0 min-w-0 flex-1 flex-col rounded-pane bg-pane shadow-pane">
          <section
            id={panelId}
            role="tabpanel"
            aria-labelledby={tabId(shown)}
            className="min-h-0 flex-1 overflow-y-auto px-5 pt-5 pb-4"
          >
            <h1 className="mb-4 text-headline font-bold text-ink">
              {t(TITLES[shown])}
            </h1>
            {shown === "recordings" && <RecordingsPage />}
            {shown === "glossary" && <GlossaryPage />}
            {shown === "capture" && <CapturePage {...page} />}
            {shown === "privacy" && (
              <PrivacyPage
                {...page}
                errorReportsForcedOff={errorReportsForcedOff}
                onPiiToggle={handlePiiToggle}
              />
            )}
            {shown === "general" && <GeneralPage {...page} version={version} />}
            {shown === "advanced" && (
              <AdvancedPage
                {...page}
                isDev={isDev}
                advancedSettings={advancedSettings}
                generationSettings={generationSettings}
                errorReportsForcedOff={errorReportsForcedOff}
              />
            )}
          </section>

          {saves && (
            <div className="flex flex-col gap-3 px-5 pt-3 pb-4">
              {saveError && (
                <p
                  role="alert"
                  className="rounded-control border border-danger/20 bg-danger/8 px-3 py-2 text-xs leading-normal text-danger"
                >
                  {t("settings.save_failed", { error: saveError })}
                </p>
              )}
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => void getCurrentWindow().close()}
                  className={`btn-secondary h-9 px-5 text-sm ${FOCUS}`}
                >
                  {t("settings.cancel")}
                </button>
                <button
                  type="button"
                  onClick={() => void handleSave()}
                  disabled={!loaded}
                  className={`btn-primary h-9 px-5 text-sm ${FOCUS}`}
                >
                  {loaded ? t("settings.save") : t("settings.loading")}
                </button>
              </div>
            </div>
          )}
        </div>
      </div>

      {showPiiConfirm && (
        <PiiConfirmModal
          onCancel={() => setShowPiiConfirm(false)}
          onAccept={() => {
            setSettings((s) => ({ ...s, skip_pii_check: true }));
            setShowPiiConfirm(false);
          }}
        />
      )}
    </div>
  );
}
