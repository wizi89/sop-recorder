use reqwest::multipart;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::output::step_meta::StepMeta;

mod capture_counts;

use capture_counts::capture_counts;

const UPLOAD_TIMEOUT_SECS: u64 = 300;

/// One screenshot as it is sent: its step number, the file it came from (for
/// the part's file name and the sidecar folder), and the bytes to upload, with
/// the review screen's boxes already burned in (review-redaction D2). The
/// upload never reads the file again.
#[derive(Debug)]
pub struct UploadScreenshot {
    pub order: u32,
    pub path: PathBuf,
    pub bytes: Vec<u8>,
}

/// Upload audio + screenshots to the generation endpoint.
/// Returns the SSE stream URL or response.
// ponytail: ten real parameters, not an abstraction waiting to happen.
#[allow(
    clippy::too_many_arguments,
    reason = "a struct would move the same list one line up and touch every caller of the upload path for a lint; revisit if an eleventh appears"
)]
pub async fn upload_multipart(
    access_token: &str,
    audio_path: &Path,
    screenshots: &[UploadScreenshot],
    guide_title: &str,
    api_url: Option<&str>,
    skip_pii_check: bool,
    pipeline_version: u8,
    generation_model: &str,
    steps: Option<&[StepMeta]>,
    pipeline_id: Option<&str>,
) -> Result<reqwest::Response, String> {
    let base_url = api_url.unwrap_or_else(|| super::auth::api_url_for_target(None));
    let url = format!("{}/generate", base_url);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(UPLOAD_TIMEOUT_SECS))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let mut form = multipart::Form::new();

    // Audio file
    let audio_bytes =
        std::fs::read(audio_path).map_err(|e| format!("Failed to read audio file: {}", e))?;
    let audio_part = multipart::Part::bytes(audio_bytes)
        .file_name("recording.wav")
        .mime_str("audio/wav")
        .map_err(|e| e.to_string())?;
    form = form.part("audio", audio_part);

    // Screenshots, as built by the caller: never re-read from disk here, so
    // every attempt sends the same (redacted) bytes.
    for shot in screenshots {
        let field_name = format!("step_{:02}", shot.order);
        let file_name = shot
            .path
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("{}.png", field_name));
        let part = multipart::Part::bytes(shot.bytes.clone())
            .file_name(file_name)
            .mime_str("image/png")
            .map_err(|e| e.to_string())?;
        form = form.part(field_name, part);
    }

    // Metadata. `steps` is only included when sidecar count matches
    // screenshot count, so the server can rely on length-equality and treat
    // absence as "no per-step metadata available -- fall back to global
    // transcript and proportional step splitting".
    let mut metadata = serde_json::json!({
        "guide_title": guide_title,
        "step_count": screenshots.len(),
        "pipeline_version": pipeline_version,
        "generation_model": generation_model,
    });
    if let Some(s) = steps {
        if s.len() == screenshots.len() && !s.is_empty() {
            metadata["steps"] = serde_json::json!(s);
        }
    }
    // The user's pipeline choice, by id only. Omitted entirely when nothing is
    // selected: absence is the normal case and the server falls through to its
    // default path.
    if let Some(id) = pipeline_id.filter(|s| !s.is_empty()) {
        metadata["pipeline_id"] = serde_json::json!(id);
    }
    let (capture_scopes, password_checks, partial_window_lists) =
        capture_counts(screenshots, steps);
    metadata["capture_scopes"] = capture_scopes;
    metadata["password_checks"] = password_checks;
    metadata["partial_window_lists"] = partial_window_lists.into();
    form = form.text("metadata", metadata.to_string());

    if skip_pii_check {
        form = form.text("skip_pii_check", "true");
    }

    let req = client
        .post(&url)
        .header("Authorization", format!("Bearer {}", access_token))
        .multipart(form);

    let response = req.send().await.map_err(|e| {
        if e.is_timeout() {
            "Request timed out (300s)".to_string()
        } else if e.is_connect() {
            "Server not reachable. Check your connection.".to_string()
        } else {
            format!("Upload failed: {}", e)
        }
    })?;

    let status = response.status();
    log::info!(
        "Upload response: {} {}",
        status.as_u16(),
        status.canonical_reason().unwrap_or("")
    );

    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        log::error!("Upload failed: {} - {}", status, body);
        // Every refusal the server authors carries {"error": code, "message":
        // German text} written for the person at the keyboard. Show that text
        // instead of the raw JSON; the body stays in the log for support.
        // The "(4xx" prefix is load-bearing: upload_with_retry matches on it to
        // decide what not to retry.
        let message = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v["message"].as_str().map(str::to_string))
            .filter(|m| !m.is_empty());
        return Err(match message {
            Some(m) => format!("({}) {}", status, m),
            None => format!("Server error ({}): {}", status, body),
        });
    }

    // For SSE, we need to return the response to stream events
    // Re-send as SSE request... actually the /generate endpoint returns SSE directly
    // So we return the response for the SSE consumer
    Ok(response)
}

/// Retry logic with exponential backoff for transient errors.
// ponytail: eleven real parameters, not an abstraction waiting to happen.
#[allow(
    clippy::too_many_arguments,
    reason = "a struct would move the same list one line up and touch every caller of the upload path for a lint; revisit if a twelfth appears"
)]
pub async fn upload_with_retry(
    access_token: &str,
    audio_path: &Path,
    screenshots: &[UploadScreenshot],
    guide_title: &str,
    api_url: Option<&str>,
    max_retries: u32,
    skip_pii_check: bool,
    pipeline_version: u8,
    generation_model: &str,
    steps: Option<&[StepMeta]>,
    pipeline_id: Option<&str>,
) -> Result<reqwest::Response, String> {
    let mut last_err = String::new();
    let delays = [1, 2, 4]; // seconds

    for attempt in 0..=max_retries {
        match upload_multipart(
            access_token,
            audio_path,
            screenshots,
            guide_title,
            api_url,
            skip_pii_check,
            pipeline_version,
            generation_model,
            steps,
            pipeline_id,
        )
        .await
        {
            Ok(resp) => return Ok(resp),
            Err(e) => {
                last_err = e.clone();

                // Don't retry 4xx errors (except 429 rate-limit and
                // 401 auth errors, which the caller can recover from
                // by refreshing the token).
                if e.contains("(4") && !e.contains("(429)") && !e.contains("(401)") {
                    return Err(e);
                }
                // 401: return immediately so the caller can refresh and retry
                if e.contains("(401)") {
                    return Err(e);
                }

                if attempt < max_retries {
                    let delay = delays.get(attempt as usize).copied().unwrap_or(4);
                    log::warn!(
                        "Upload attempt {} failed: {}. Retrying in {}s...",
                        attempt + 1,
                        e,
                        delay
                    );
                    tokio::time::sleep(Duration::from_secs(delay)).await;
                }
            }
        }
    }

    Err(last_err)
}
