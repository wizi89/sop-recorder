import type { Dispatch, SetStateAction } from "react";
import { useTranslation } from "../../hooks/useTranslation";
import type { AppSettings, GenerationSettings } from "../../lib/tauri";
import { DevFailureTriggers } from "../DevFailureTriggers";
import { Panel, Row, SELECT } from "./controls";

export const FALLBACK_GENERATION_SETTINGS: GenerationSettings = {
  pipeline_versions: [1, 2],
  models: ["azure/gpt-5.4"],
  default_model: "azure/gpt-5.4",
};

function modelLabel(model: string): string {
  const name = model.split("/").pop() || model;
  return name
    .replace(/^gpt-/, "GPT-")
    .replace(/^claude-/, "Claude ")
    .replace(/-/g, " ");
}

/**
 * "Erweitert". The three engineering settings show only for orgs the server
 * flags with `features.advanced_settings`, so Production/Staging switching
 * never ships to end users. The failure triggers show only in dev builds.
 */
export function AdvancedPage({
  settings,
  setSettings,
  loaded,
  isDev,
  advancedSettings,
  generationSettings,
  errorReportsForcedOff,
}: {
  settings: AppSettings;
  setSettings: Dispatch<SetStateAction<AppSettings>>;
  loaded: boolean;
  isDev: boolean;
  advancedSettings: boolean;
  generationSettings: GenerationSettings;
  errorReportsForcedOff: boolean;
}) {
  const { t } = useTranslation();
  const versions = generationSettings.pipeline_versions.length
    ? generationSettings.pipeline_versions
    : FALLBACK_GENERATION_SETTINGS.pipeline_versions;
  const models = generationSettings.models.length
    ? generationSettings.models
    : FALLBACK_GENERATION_SETTINGS.models;
  return (
    <div className="flex flex-col gap-6">
      {advancedSettings && (
        <Panel>
          <Row
            label={t("settings.pipeline_label")}
            htmlFor="pipeline-version"
            control={
              <select
                id="pipeline-version"
                value={settings.pipeline_version}
                disabled={!loaded}
                onChange={(e) =>
                  setSettings((s) => ({
                    ...s,
                    pipeline_version: Number(e.target.value),
                  }))
                }
                className={SELECT}
              >
                {versions.map((version) => (
                  <option key={version} value={version}>
                    V{version}
                  </option>
                ))}
              </select>
            }
          />
          <Row
            label={t("settings.model_label")}
            htmlFor="generation-model"
            control={
              <select
                id="generation-model"
                value={settings.generation_model}
                disabled={!loaded}
                onChange={(e) =>
                  setSettings((s) => ({
                    ...s,
                    generation_model: e.target.value,
                  }))
                }
                className={SELECT}
              >
                {models.map((model) => (
                  <option key={model} value={model}>
                    {modelLabel(model)}
                  </option>
                ))}
              </select>
            }
          />
          {/* The Local option only renders in dev builds since it points at
              localhost; advanced orgs running a release binary should only
              ever see Production/Staging. */}
          <Row
            label={t("settings.upload_to")}
            htmlFor="upload-target"
            control={
              <select
                id="upload-target"
                value={
                  settings.upload_target === "Staging"
                    ? "Staging"
                    : settings.upload_target === "Local" && isDev
                      ? "Local"
                      : "Production"
                }
                onChange={(e) =>
                  setSettings((s) => ({
                    ...s,
                    upload_target:
                      e.target.value === "Staging" ||
                      (e.target.value === "Local" && isDev)
                        ? e.target.value
                        : null,
                  }))
                }
                disabled={!loaded}
                className={SELECT}
              >
                {isDev && <option value="Local">Local</option>}
                <option value="Staging">Staging</option>
                <option value="Production">Production</option>
              </select>
            }
          />
        </Panel>
      )}

      {/* `import.meta.env.DEV` keeps the triggers out of the production
          bundle, and the Rust side is behind `debug_assertions` as well, so a
          release build has neither the button nor the panic. There is no other
          way to reach a panic by hand: `withGlobalTauri` is off, so the
          console cannot invoke. */}
      {import.meta.env.DEV && (
        <Panel>
          <div className="bg-inset px-4 py-3">
            <DevFailureTriggers
              silent={
                settings.error_reports === "never" || errorReportsForcedOff
              }
              forcedOff={errorReportsForcedOff}
            />
          </div>
        </Panel>
      )}
    </div>
  );
}
