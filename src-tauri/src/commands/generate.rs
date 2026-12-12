use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, State};
use tauri_plugin_store::StoreExt;

use crate::commands::auth::SessionCache;
use crate::network::{auth as net_auth, export, jobs, sse, upload};
use crate::output::{pending, step_meta};
use crate::state::{AppState, RecordingStatus};

pub mod catch_up;
mod handoff;
mod inputs;
mod notify;
mod redact;
mod save;

use inputs::{collect_step_screenshots, steps_for_upload};

use redact::build_upload_screenshots;
pub use redact::REDACTION_REFUSAL;

static GENERATING: AtomicBool = AtomicBool::new(false);

/// How a generation the server accepted went on.
#[derive(serde::Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GenerationOutcome {
    /// The guide is saved in the recording's folder (the SSE stream).
    Done,
    /// The server queued the job (`202`); it is followed in the background
    /// and the app is ready for the next recording.
    HandedOff,
}

#[tauri::command]
pub async fn run_generation(
    output_dir: String,
    app: tauri::AppHandle,
    session: State<'_, SessionCache>,
    state: State<'_, AppState>,
) -> Result<GenerationOutcome, String> {
    // Prevent concurrent/duplicate generation calls
    if GENERATING.swap(true, Ordering::SeqCst) {
        return Err("Generation already in progress".into());
    }

    crate::error_reports::set_phase(crate::error_reports::Phase::Processing);
    let result = run_generation_inner(output_dir, app, session, state.clone()).await;
    GENERATING.store(false, Ordering::SeqCst);
    if result.is_err() {
        // Here rather than at each early return, so a new one cannot forget
        // it and leave the app showing "Processing" with nothing processing.
        *state
            .recording_status
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = RecordingStatus::Idle;
    }
    crate::error_reports::set_phase(crate::error_reports::Phase::Idle);
    result
}

/// The user's `upload_target` setting, if any.
fn upload_target(app: &tauri::AppHandle) -> Option<String> {
    app.store("settings.json").ok().and_then(|store| {
        store
            .get("upload_target")
            .and_then(|v| v.as_str().map(String::from))
    })
}

/// The API the user's `upload_target` setting names, if any.
fn api_url(app: &tauri::AppHandle) -> Option<String> {
    upload_target(app).map(|target| net_auth::api_url_for_target(Some(&target)).to_string())
}

/// The web app of the same environment, for the link in a notification.
fn web_base(app: &tauri::AppHandle) -> &'static str {
    crate::config::webapp_url_for_target(upload_target(app).as_deref())
}

async fn run_generation_inner(
    output_dir: String,
    app: tauri::AppHandle,
    session: State<'_, SessionCache>,
    state: State<'_, AppState>,
) -> Result<GenerationOutcome, String> {
    let output_path = PathBuf::from(&output_dir);

    // Wait for any in-flight screenshot captures to finish
    let in_flight = state
        .in_flight_captures
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(counter) = in_flight {
        if counter.load(std::sync::atomic::Ordering::SeqCst) > 0 {
            let _ = app.emit(
                "sse:status",
                sse::SSEStatusPayload {
                    message: "Screenshots werden verarbeitet...".into(),
                },
            );
            let stuck = super::recording::wait_for_captures(
                &counter,
                super::recording::CAPTURE_DRAIN_TIMEOUT,
            )
            .await;
            // Generating without the stuck ones beats waiting forever: the
            // steps that did finish are on disk, and the guide is built
            // from what is there.
            if stuck > 0 {
                log::warn!("run_generation: going ahead with {stuck} capture(s) still unfinished");
            }
        }
    }

    // Refresh access token before upload to prevent expiration errors.
    // Supabase JWTs expire after ~1 hour; refreshing here ensures every
    // generation uses a valid token, even after long recordings.
    let api_base = super::auth::get_api_base(&app);
    let access_token = match net_auth::refresh_session(api_base).await {
        Ok(Some(auth)) => {
            let token = auth.access_token.clone();
            *session
                .access_token
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(auth.access_token);
            if let Some(email) = auth.email {
                *session.email.lock().unwrap_or_else(|e| e.into_inner()) = Some(email);
            }
            log::info!("Token refreshed before upload");
            token
        }
        Ok(None) | Err(_) => {
            // Refresh failed -- fall back to cached token
            log::warn!("Token refresh failed, using cached token");
            session
                .access_token
                .lock()
                .unwrap()
                .clone()
                .ok_or("Not logged in")?
        }
    };

    // Collect audio + screenshot paths
    let audio_path = output_path.join("recording.wav");
    if !audio_path.exists() {
        return Err("Audio file not found".into());
    }

    let screenshots_dir = output_path.join("screenshots");
    let screenshot_paths = collect_step_screenshots(&screenshots_dir)?;

    log::info!(
        "generate: {} screenshot(s) from {} (steps {:?}..{:?})",
        screenshot_paths.len(),
        screenshots_dir.display(),
        screenshot_paths.first().map(|(n, _)| *n),
        screenshot_paths.last().map(|(n, _)| *n),
    );

    if screenshot_paths.is_empty() {
        return Err("No screenshots found".into());
    }

    // Get guide title from pending.json or dirname
    let guide_title = pending::read_pending(&output_path)
        .and_then(|meta| {
            meta.get("guide_title")
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .unwrap_or_else(|| {
            output_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "SOP".to_string())
        });

    // Read per-step sidecar JSONs alongside the PNGs. The server pairs these to
    // the screenshots positionally and only when the two lengths agree, so a
    // divergence (a PNG deleted by hand, a sidecar that failed to write) has to
    // drop the array rather than ship a misaligned one: every step after the
    // divergence would otherwise be described against the wrong image.
    //
    // Both sides survive gaps now, so the ordinary failed-capture case keeps
    // its alignment instead of losing the recording's narration.
    let step_metas = step_meta::read_all(&screenshots_dir);
    let steps_arg = steps_for_upload(&step_metas, screenshot_paths.len());

    // The bytes to upload, boxes burned in, built once for every attempt.
    let upload_screenshots = build_upload_screenshots(&screenshots_dir, &screenshot_paths)?;

    // Read skip_pii_check setting
    let skip_pii_check = app
        .store("settings.json")
        .ok()
        .and_then(|store| store.get("skip_pii_check").and_then(|v| v.as_bool()))
        .unwrap_or(false);

    // Read pipeline_version setting (1 = fast/v1, 2 = high quality/v2)
    let pipeline_version: u8 = app
        .store("settings.json")
        .ok()
        .and_then(|store| store.get("pipeline_version").and_then(|v| v.as_u64()))
        .map(|v| v as u8)
        .unwrap_or(1);

    // Read generation_model setting
    let generation_model: String = app
        .store("settings.json")
        .ok()
        .and_then(|store| {
            store
                .get("generation_model")
                .and_then(|v| v.as_str().map(String::from))
        })
        .unwrap_or_else(|| "azure/gpt-5.4".to_string());

    // The user's pipeline choice from the review screen. Independent of the
    // advanced-settings gate: every org may pick a pipeline, no org sees the
    // pipeline_version / model / upload-target controls unless allowlisted.
    let pipeline_id = super::pipelines::selected_pipeline_id(&app);

    // Honor upload_target unconditionally. The Settings UI only exposes
    // the dropdown to orgs in ADVANCED_SETTINGS_ORGS (server-driven via
    // features.advanced_settings), so end users can't accidentally route
    // their traffic away from production.
    let api_url = api_url(&app);

    // Upload with retry.
    // If the first attempt fails with 401 (token invalid despite refresh),
    // refresh the token once more and retry.  This covers clock-skew,
    // server-side revocation, and network-blip-during-refresh scenarios.
    let accepted = match upload::upload_with_retry(
        &access_token,
        &audio_path,
        &upload_screenshots,
        &guide_title,
        api_url.as_deref(),
        3,
        skip_pii_check,
        pipeline_version,
        &generation_model,
        steps_arg,
        pipeline_id.as_deref(),
    )
    .await
    {
        Ok(resp) => resp,
        Err(e) if e.contains("(401)") => {
            log::warn!("Upload returned 401 -- attempting second token refresh");
            let fresh_token = match net_auth::refresh_session(api_base).await {
                Ok(Some(auth)) => {
                    let token = auth.access_token.clone();
                    *session
                        .access_token
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = Some(auth.access_token);
                    if let Some(email) = auth.email {
                        *session.email.lock().unwrap_or_else(|e| e.into_inner()) = Some(email);
                    }
                    token
                }
                _ => {
                    // Refresh permanently failed -- signal frontend to re-login
                    *session
                        .access_token
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = None;
                    let _ = app.emit("auth:session_expired", ());
                    return Err("Sitzung abgelaufen. Bitte erneut anmelden.".into());
                }
            };

            upload::upload_with_retry(
                &fresh_token,
                &audio_path,
                &upload_screenshots,
                &guide_title,
                api_url.as_deref(),
                1, // single retry -- if this also fails, give up
                skip_pii_check,
                pipeline_version,
                &generation_model,
                steps_arg,
                pipeline_id.as_deref(),
            )
            .await
            .map_err(|e| {
                if e.contains("(401)") {
                    // Even the fresh token was rejected -- force re-login
                    *session
                        .access_token
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = None;
                    let _ = app.emit("auth:session_expired", ());
                    "Sitzung abgelaufen. Bitte erneut anmelden.".to_string()
                } else {
                    e
                }
            })?
        }
        Err(e) => return Err(e),
    };

    let response = match accepted {
        upload::Accepted::HandedOff { job_id } => {
            handoff::hand_off(
                &output_path,
                job_id,
                &guide_title,
                access_token,
                api_url,
                api_base,
                web_base(&app),
            );
            *state
                .recording_status
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = RecordingStatus::Idle;
            return Ok(GenerationOutcome::HandedOff);
        }
        upload::Accepted::Stream(response) => response,
    };

    // Consume SSE stream.
    // If the stream drops mid-generation (network issue), the server keeps
    // running the generation task.  We capture the job_id early so we can
    // poll for the result instead of losing it.
    let mut captured_job_id: Option<String> = None;
    let result = match sse::consume_sse_stream(response, &app, &mut captured_job_id).await {
        Ok(r) => r,
        Err(e) => {
            if let Some(ref job_id) = captured_job_id {
                // Not a failure: the server keeps running the job, and the
                // result is fetched by polling. Reported to the user as the
                // recovery it is -- "unterbrochen" read as data loss in the
                // 2026-09-03 test for two generations that both completed.
                log::warn!(
                    "SSE stream dropped ({}); job_id={} is still running, \
                     polling for its result",
                    e,
                    job_id
                );
                let _ = app.emit(
                    "sse:status",
                    sse::SSEStatusPayload {
                        message:
                            "Verbindung wird wiederhergestellt -- die Verarbeitung läuft weiter..."
                                .into(),
                    },
                );
                jobs::poll_job_result(&access_token, job_id, api_url.as_deref(), api_base, 40)
                    .await
                    .map_err(|e| e.to_string())?
            } else {
                return Err(e);
            }
        }
    };

    let _ = app.emit(
        "sse:status",
        sse::SSEStatusPayload {
            message: "PDF wird heruntergeladen...".into(),
        },
    );
    let (token, url, dir) = (&access_token, api_url.as_deref(), &output_path);
    save::save_result(&result, &output_path, |pdf_url| async move {
        export::download_pdf(token, &pdf_url, url, api_base, dir).await
    })
    .await?;

    // Clear pending marker
    pending::clear_pending(&output_path);

    *state
        .recording_status
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = RecordingStatus::Done;

    Ok(GenerationOutcome::Done)
}

#[cfg(test)]
mod tests;
