import type { Dispatch, SetStateAction } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { useTranslation } from "../../hooks/useTranslation";
import type { AppSettings } from "../../lib/tauri";
import { ThemeSwitch } from "../ThemeSwitch";
import { Panel, PathField, Row, Switch } from "./controls";

/** "Allgemein": output folder, light/dark, beta channel, log folder. */
export function GeneralPage({
  settings,
  setSettings,
  loaded,
  version,
}: {
  settings: AppSettings;
  setSettings: Dispatch<SetStateAction<AppSettings>>;
  loaded: boolean;
  /** The running version, only so the beta note can name it. */
  version: string | null;
}) {
  const { t } = useTranslation();

  const browse = async () => {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: t("settings.choose"),
    });
    if (selected) setSettings((s) => ({ ...s, output_dir: selected }));
  };

  // Switching the channel off does not move the installation back down: the
  // updater only ever offers a higher version. Bounded, though -- an rc is a
  // semver prerelease of the next stable, so 0.19.0 outranks 0.19.0-rc.1 and
  // picks the user up. Said out loud because otherwise the wait reads as a
  // broken updater. A prerelease carries a hyphen: 0.19.0-rc.1.
  const leavingBeta = !settings.beta_updates && version?.includes("-");

  return (
    <Panel>
      <Row
        label={t("settings.workflows_dir")}
        htmlFor="output-dir"
        below={
          <PathField
            id="output-dir"
            value={settings.output_dir}
            disabled={!loaded}
            onChange={(output_dir) =>
              setSettings((s) => ({ ...s, output_dir }))
            }
            action={t("settings.choose")}
            actionDisabled={!loaded}
            onAction={() => void browse()}
          />
        }
      />
      <ThemeSwitch />
      <Row
        label={t("settings.beta_updates")}
        htmlFor="beta-updates"
        hintId="beta-updates-hint"
        hint={
          leavingBeta && version
            ? t("settings.beta_updates_leaving", {
                version,
                stable: version.split("-")[0],
              })
            : undefined
        }
        control={
          <Switch
            id="beta-updates"
            checked={settings.beta_updates}
            disabled={!loaded}
            describedBy={leavingBeta ? "beta-updates-hint" : undefined}
            onChange={() =>
              setSettings((s) => ({ ...s, beta_updates: !s.beta_updates }))
            }
          />
        }
      />
      {/* Shown, not chosen: the log plugin's target is fixed before the app
          handle exists, so a path typed here would be a setting that changes
          nothing -- which is what it was, and it named a directory that did
          not exist on macOS besides. */}
      <Row
        label={t("settings.logs_dir")}
        htmlFor="logs-dir"
        below={
          <PathField
            id="logs-dir"
            value={settings.logs_dir}
            readOnly
            action={t("settings.reveal")}
            actionDisabled={!loaded || !settings.logs_dir}
            onAction={() => void revealItemInDir(settings.logs_dir)}
          />
        }
      />
    </Panel>
  );
}
