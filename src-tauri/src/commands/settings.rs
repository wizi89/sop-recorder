use serde::{Deserialize, Serialize};
use tauri::Manager;
use tauri_plugin_store::StoreExt;

const STORE_FILENAME: &str = "settings.json";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AppSettings {
    pub output_dir: String,
    pub logs_dir: String,
    pub hide_from_screenshots: bool,
    #[serde(default)]
    pub upload_target: Option<String>,
    #[serde(default)]
    pub skip_pii_check: bool,
    #[serde(default = "default_pipeline_version")]
    pub pipeline_version: u8,
    #[serde(default = "default_generation_model")]
    pub generation_model: String,
    /// `ask`, `always` or `never` (design D1). Defaults to `ask`, so a
    /// settings file written by an older build loads as "ask before sending"
    /// rather than as a mode the user never chose.
    #[serde(default = "default_error_reports")]
    pub error_reports: String,
    /// Opt in to the beta channel. Off means `releases/latest`, which GitHub
    /// keeps free of prereleases; on means the rolling `beta` release. Read by
    /// `commands::updater`, which is the only thing that can vary the endpoint.
    #[serde(default)]
    pub beta_updates: bool,
    /// `active_window` or `monitor` (privacy-capture D8). Missing keys read as
    /// the privacy default, so an existing install that never chose a mode
    /// records the active window after the update.
    #[serde(default = "default_capture_mode")]
    pub capture_mode: String,
    #[serde(default = "default_mask_passwords")]
    pub mask_passwords: bool,
}

/// The two privacy settings a recording holds from its start to its end
/// (privacy-capture D8). Read once by `start_recording`, never re-read while
/// the recording runs, so a change in the settings window applies to the next
/// recording only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureSettings {
    pub monitor_mode: bool,
    pub mask_passwords: bool,
}

/// The privacy settings from a store, by key, with the defaults for every key
/// that is missing or holds something unexpected. The one read path behind
/// `get_settings` and `start_recording`, so the two cannot disagree.
pub fn read_capture_settings(get: impl Fn(&str) -> Option<serde_json::Value>) -> CaptureSettings {
    CaptureSettings {
        monitor_mode: get("capture_mode").and_then(|v| v.as_str().map(String::from))
            == Some("monitor".into()),
        mask_passwords: get("mask_passwords")
            .and_then(|v| v.as_bool())
            .unwrap_or_else(default_mask_passwords),
    }
}

fn default_capture_mode() -> String {
    "active_window".to_string()
}

fn default_mask_passwords() -> bool {
    true
}

/// The value `logs_dir` should be corrected to, or `None` when the stored one
/// is already right.
///
/// The log directory is not a user choice -- nothing reads the stored value,
/// and the log plugin's target is fixed before an `AppHandle` exists -- so a
/// settings file that disagrees with reality is simply wrong, and is corrected
/// at startup rather than left until the next save.
fn logs_dir_correction(stored: Option<&str>, actual: &str) -> Option<String> {
    (stored != Some(actual)).then(|| actual.to_string())
}

fn default_pipeline_version() -> u8 {
    1
}

fn default_generation_model() -> String {
    "azure/gpt-5.4".to_string()
}

fn default_error_reports() -> String {
    crate::error_reports::ReportMode::Ask.as_str().to_string()
}

impl AppSettings {
    /// Write defaults to the store if no settings have been saved yet.
    /// For upgrades from older versions, preserves the legacy workflows folder
    /// if it already contains recordings.
    pub fn initialize(app: &tauri::AppHandle) {
        let Ok(store) = tauri_plugin_store::StoreExt::store(app, STORE_FILENAME) else {
            return;
        };
        let mut defaults = Self::defaults(app);

        // If output_dir already exists in the store, settings were previously
        // saved -- but the log directory is not the user's choice and a file
        // written by an earlier build may name a directory nothing writes to.
        // Corrected here rather than only on the next save, so the file and the
        // application never disagree about where the logs are.
        if store.get("output_dir").is_some() {
            let stored = store
                .get("logs_dir")
                .and_then(|v| v.as_str().map(String::from));
            if let Some(correction) = logs_dir_correction(stored.as_deref(), &defaults.logs_dir) {
                log::info!(
                    "Correcting the stored log directory from {:?} to {}",
                    stored,
                    correction,
                );
                store.set("logs_dir", serde_json::json!(correction));
            }
            return;
        }

        // TODO(cleanup): Remove this legacy migration once all users have updated
        // past v0.8.x. Added 2026-03-31.
        let legacy_dir = dirs_next::document_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("CogniClone Workflows");
        if legacy_dir.is_dir() {
            defaults.output_dir = legacy_dir.to_string_lossy().to_string();
        }

        store.set("output_dir", serde_json::json!(defaults.output_dir));
        store.set("logs_dir", serde_json::json!(defaults.logs_dir));
        store.set(
            "hide_from_screenshots",
            serde_json::json!(defaults.hide_from_screenshots),
        );
        store.set("skip_pii_check", serde_json::json!(defaults.skip_pii_check));
        store.set(
            "pipeline_version",
            serde_json::json!(defaults.pipeline_version),
        );
        store.set(
            "generation_model",
            serde_json::json!(defaults.generation_model),
        );
        store.set("error_reports", serde_json::json!(defaults.error_reports));
        store.set("beta_updates", serde_json::json!(defaults.beta_updates));
    }

    pub fn defaults(app: &tauri::AppHandle) -> Self {
        let product_name = &app.config().product_name;
        let name = product_name.as_deref().unwrap_or("cogniclone");

        let docs = dirs_next::document_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join(format!("{} Workflows", name));
        // The directory the log plugin actually writes to. `tauri-plugin-log`
        // defaults to `TargetKind::LogDir`, which resolves to `app_log_dir()`;
        // this used to derive its own path from `app_local_data_dir()/logs`
        // instead. The two coincide on Windows and differ on macOS
        // (`~/Library/Logs/<id>` against `~/Library/Application Support/<id>/logs`),
        // which is why settings.json named a directory that did not exist and
        // only the macOS test caught it.
        let app_data = app.path().app_log_dir().unwrap_or_else(|_| {
            dirs_next::data_local_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("."))
                .join(name)
                .join("logs")
        });

        Self {
            output_dir: docs.to_string_lossy().to_string(),
            logs_dir: app_data.to_string_lossy().to_string(),
            hide_from_screenshots: true,
            upload_target: None,
            skip_pii_check: false,
            pipeline_version: 1,
            generation_model: default_generation_model(),
            error_reports: default_error_reports(),
            beta_updates: false,
            capture_mode: default_capture_mode(),
            mask_passwords: default_mask_passwords(),
        }
    }
}

/// Push the current settings into `crate::error_reports`, which holds them in
/// lock-free globals so the panic hook can read them without touching the
/// store (design D5).
pub fn publish_error_report_context(settings: &AppSettings) {
    crate::error_reports::set_mode(crate::error_reports::resolve_mode(
        Some(settings.error_reports.as_str()),
        crate::runtime_config::runtime().error_reports_forced_off(),
    ));
    crate::error_reports::set_context(crate::error_reports::ReportContext {
        settings: crate::error_reports::ReportSettings {
            // Validated like every other reader: a report from a release
            // build never names a `Local` the payload carried.
            upload_target: crate::config::upload_target(settings.upload_target.as_deref())
                .map(String::from),
            pipeline_version: settings.pipeline_version,
            generation_model: settings.generation_model.clone(),
            hide_from_screenshots: settings.hide_from_screenshots,
            skip_pii_check: settings.skip_pii_check,
        },
        output_dir: Some(settings.output_dir.clone()),
    });
}

#[tauri::command]
pub async fn get_settings(app: tauri::AppHandle) -> Result<AppSettings, String> {
    let store = app.store(STORE_FILENAME).map_err(|e| e.to_string())?;
    let defaults = AppSettings::defaults(&app);

    let output_dir = store
        .get("output_dir")
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or(defaults.output_dir);
    let logs_dir = store
        .get("logs_dir")
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or(defaults.logs_dir);
    let hide_from_screenshots = store
        .get("hide_from_screenshots")
        .and_then(|v| v.as_bool())
        .unwrap_or(defaults.hide_from_screenshots);

    let upload_target =
        upload_target_from(|key| store.get(key), crate::config::LOCAL_TARGET_ALLOWED)
            .map(String::from);

    let skip_pii_check = store
        .get("skip_pii_check")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let pipeline_version = store
        .get("pipeline_version")
        .and_then(|v| v.as_u64())
        .map(|v| v as u8)
        .unwrap_or(1);

    let generation_model = store
        .get("generation_model")
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_else(default_generation_model);

    let error_reports = store
        .get("error_reports")
        .and_then(|v| v.as_str().map(String::from))
        .filter(|mode| matches!(mode.as_str(), "ask" | "always" | "never"))
        .unwrap_or_else(default_error_reports);

    let beta_updates = store
        .get("beta_updates")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let capture = read_capture_settings(|key| store.get(key));

    Ok(AppSettings {
        output_dir,
        logs_dir,
        hide_from_screenshots,
        upload_target,
        skip_pii_check,
        pipeline_version,
        generation_model,
        error_reports,
        beta_updates,
        capture_mode: if capture.monitor_mode {
            "monitor".to_string()
        } else {
            default_capture_mode()
        },
        mask_passwords: capture.mask_passwords,
    })
}

#[tauri::command]
pub async fn save_settings(app: tauri::AppHandle, settings: AppSettings) -> Result<(), String> {
    let store = app.store(STORE_FILENAME).map_err(|e| e.to_string())?;

    store.set("output_dir", serde_json::json!(settings.output_dir));
    store.set("logs_dir", serde_json::json!(settings.logs_dir));
    store.set(
        "hide_from_screenshots",
        serde_json::json!(settings.hide_from_screenshots),
    );

    match crate::config::upload_target(settings.upload_target.as_deref()) {
        Some(target) => store.set("upload_target", serde_json::json!(target)),
        None => {
            store.delete("upload_target");
        }
    }

    store.set("skip_pii_check", serde_json::json!(settings.skip_pii_check));
    store.set(
        "pipeline_version",
        serde_json::json!(settings.pipeline_version),
    );
    store.set(
        "generation_model",
        serde_json::json!(settings.generation_model),
    );
    store.set("beta_updates", serde_json::json!(settings.beta_updates));
    if matches!(settings.error_reports.as_str(), "ask" | "always" | "never") {
        store.set("error_reports", serde_json::json!(settings.error_reports));
    }
    if matches!(settings.capture_mode.as_str(), "active_window" | "monitor") {
        store.set("capture_mode", serde_json::json!(settings.capture_mode));
    }
    store.set("mask_passwords", serde_json::json!(settings.mask_passwords));

    // Written through before this returns, rather than left to the store
    // plugin's 100 ms debounce. The settings window closes the moment this
    // resolves, and a save the user watched complete has to be on disk: an
    // unflushed write is indistinguishable from a successful one, which is
    // half of why the 2026-09-03 test spent an hour on a wrong assumption
    // about the app's state.
    store.save().map_err(|e| {
        log::error!("Failed to write settings to disk: {}", e);
        format!("Einstellungen konnten nicht gespeichert werden: {}", e)
    })?;

    // The mode and the settings subset a report carries have both just
    // changed, and the panic hook reads them from memory rather than from the
    // store, so the copy it reads has to be refreshed here.
    publish_error_report_context(&settings);

    Ok(())
}

/// The user's `upload_target`, validated for this build. Every reader of the
/// setting goes through here -- sign-in, refresh, generation, web links -- so
/// a release build never routes to a `Local` a dev build left in the shared
/// store (`config::LOCAL_TARGET_ALLOWED`).
pub fn stored_upload_target(app: &tauri::AppHandle) -> Option<&'static str> {
    let store = app.store(STORE_FILENAME).ok()?;
    upload_target_from(|key| store.get(key), crate::config::LOCAL_TARGET_ALLOWED)
}

fn upload_target_from(
    get: impl Fn(&str) -> Option<serde_json::Value>,
    local_allowed: bool,
) -> Option<&'static str> {
    let raw = get("upload_target");
    crate::config::validate_upload_target(raw.as_ref().and_then(|v| v.as_str()), local_allowed)
}

#[tauri::command]
pub async fn get_webapp_url(app: tauri::AppHandle) -> Result<String, String> {
    Ok(crate::config::webapp_url_for_target(stored_upload_target(&app)).to_string())
}

/// Whether the installation has switched error reports off (design D1). The
/// settings page disables its control and shows a note when this is true.
#[tauri::command]
pub async fn are_error_reports_forced_off() -> bool {
    crate::runtime_config::runtime().error_reports_forced_off()
}

#[tauri::command]
pub async fn is_updater_enabled() -> bool {
    crate::runtime_config::runtime()
        .updater_enabled
        .unwrap_or(true)
}

#[cfg(test)]
mod tests;
