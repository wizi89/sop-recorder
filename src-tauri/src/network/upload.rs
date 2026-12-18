use reqwest::multipart;
use std::future::Future;
use std::time::Duration;

use crate::output::step_meta::StepMeta;

mod capture_counts;

use capture_counts::capture_counts;

const UPLOAD_TIMEOUT_SECS: u64 = 300;

/// One screenshot as it is sent: its step number and the bytes to upload,
/// with the review screen's boxes already burned in (review-redaction D2).
/// The part's file name is built from the step number, `step_NN.png`.
#[derive(Debug)]
pub struct UploadScreenshot {
    pub order: u32,
    pub bytes: Vec<u8>,
}

/// What the server did with an accepted upload.
#[derive(Debug)]
pub enum Accepted {
    /// `202`: the job is queued and no stream is opened; its result is
    /// fetched later from `GET /generate/{job_id}/result`.
    HandedOff { job_id: String },
    /// Any other 2xx: a server that ignores `Prefer: respond-async` answers
    /// with the SSE stream, read by `sse::consume_sse_stream`.
    Stream(reqwest::Response),
}

/// One send of a recording: what every attempt uploads, the same each time.
#[derive(Debug, Clone, Copy)]
pub struct Upload<'a> {
    /// The WAV file's bytes.
    pub audio: &'a [u8],
    pub screenshots: &'a [UploadScreenshot],
    pub guide_title: &'a str,
    pub skip_pii_check: bool,
    pub pipeline_version: u8,
    pub generation_model: &'a str,
    pub steps: Option<&'a [StepMeta]>,
    pub pipeline_id: Option<&'a str>,
    /// The upload key, sent as `Idempotency-Key`: the same on every attempt
    /// and re-send of one send, so the server answers a repeat with the job
    /// it already queued.
    pub upload_key: &'a str,
}

/// Upload audio + screenshots to the generation endpoint, asking for
/// asynchronous generation (`Prefer: respond-async`).
pub async fn upload_multipart(
    access_token: &str,
    api_url: Option<&str>,
    upload: &Upload<'_>,
) -> Result<Accepted, UploadError> {
    let Upload {
        audio,
        screenshots,
        guide_title,
        skip_pii_check,
        pipeline_version,
        generation_model,
        steps,
        pipeline_id,
        upload_key,
    } = *upload;
    let base_url = api_url.unwrap_or_else(|| super::auth::api_url_for_target(None));
    let url = format!("{}/generate", base_url);

    let client = super::client::api_client(Some(Duration::from_secs(UPLOAD_TIMEOUT_SECS)));

    let mut form = multipart::Form::new();

    // Audio file
    let audio_part = multipart::Part::bytes(audio.to_vec())
        .file_name("recording.wav")
        .mime_str("audio/wav")
        .map_err(|e| e.to_string())?;
    form = form.part("audio", audio_part);

    // Screenshots, as built by the caller: never re-read from disk here, so
    // every attempt sends the same (redacted) bytes.
    for shot in screenshots {
        let field_name = format!("step_{:02}", shot.order);
        let file_name = format!("{}.png", field_name);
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
        .header("Prefer", "respond-async")
        .header("Idempotency-Key", upload_key)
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

    if let Err(text) = super::client::update_required(status) {
        // A 4xx: upload_with_retry does not repeat it.
        return Err(UploadError::Status { code: status, text });
    }
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        log::error!("Upload failed: {} - {}", status, body);
        // Every refusal the server authors carries {"error": code, "message":
        // German text} written for the person at the keyboard. Show that text
        // instead of the raw JSON; the body stays in the log for support.
        // The status code travels with the text: upload_with_retry and
        // upload_refreshing_once decide on the code, never on the text.
        let message = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v["message"].as_str().map(str::to_string))
            .filter(|m| !m.is_empty());
        let text = match message {
            Some(m) => format!("({}) {}", status, m),
            None => format!("Server error ({}): {}", status, body),
        };
        return Err(UploadError::Status { code: status, text });
    }

    if status == reqwest::StatusCode::ACCEPTED {
        let body: serde_json::Value = response.json().await.unwrap_or_default();
        return match body["job_id"].as_str().filter(|id| !id.is_empty()) {
            Some(job_id) => Ok(Accepted::HandedOff {
                job_id: job_id.to_string(),
            }),
            None => Err(UploadError::Other(format!("{NO_JOB_ID} {body}"))),
        };
    }
    Ok(Accepted::Stream(response))
}

/// Why an upload failed. `Display` is the text the person sees.
#[derive(Debug)]
pub enum UploadError {
    /// The server answered with a non-2xx status.
    Status {
        code: reqwest::StatusCode,
        text: String,
    },
    /// Anything else: no answer, a timeout, a 202 without a job id.
    Other(String),
}

impl UploadError {
    pub fn is_unauthorized(&self) -> bool {
        matches!(self, UploadError::Status { code, .. } if *code == reqwest::StatusCode::UNAUTHORIZED)
    }
}

impl std::fmt::Display for UploadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UploadError::Status { text, .. } | UploadError::Other(text) => f.write_str(text),
        }
    }
}

impl From<String> for UploadError {
    fn from(text: String) -> Self {
        UploadError::Other(text)
    }
}

/// A 202 whose body names no job: the server queued one all the same.
const NO_JOB_ID: &str = "Server accepted the upload without a job id (202):";

/// 429, 5xx, network errors and a 202 without a job id are worth another
/// attempt: the upload key makes the server answer a repeat with the job it
/// already queued. Other 4xx are not, and 401 goes back at once so the caller
/// can refresh the token and retry.
fn is_retryable(error: &UploadError) -> bool {
    match error {
        UploadError::Status { code, .. } => {
            *code == reqwest::StatusCode::TOO_MANY_REQUESTS || !code.is_client_error()
        }
        UploadError::Other(_) => true,
    }
}

/// Retry logic with exponential backoff for transient errors.
pub async fn upload_with_retry(
    access_token: &str,
    api_url: Option<&str>,
    max_retries: u32,
    upload: &Upload<'_>,
) -> Result<Accepted, UploadError> {
    let delays = [1, 2, 4]; // seconds
    let mut attempt = 0;
    loop {
        let e = match upload_multipart(access_token, api_url, upload).await {
            Ok(resp) => return Ok(resp),
            Err(e) => e,
        };
        if !is_retryable(&e) || attempt >= max_retries {
            return Err(e);
        }
        let delay = delays.get(attempt as usize).copied().unwrap_or(4);
        log::warn!(
            "Upload attempt {} failed: {}. Retrying in {}s...",
            attempt + 1,
            e,
            delay
        );
        tokio::time::sleep(Duration::from_secs(delay)).await;
        attempt += 1;
    }
}

/// `upload_with_retry`, and on a 401 one token refresh and one more send.
/// `refresh` is called at most once and yields the new access token (`None`:
/// no session to refresh, and the 401 comes back). A 401 on the fresh token
/// comes back too, so the caller can ask the person to sign in again.
pub async fn upload_refreshing_once<F, Fut>(
    access_token: &str,
    api_url: Option<&str>,
    upload: &Upload<'_>,
    refresh: F,
) -> Result<Accepted, UploadError>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<Option<String>, String>>,
{
    match upload_with_retry(access_token, api_url, 3, upload).await {
        Err(e) if e.is_unauthorized() => {
            log::warn!("Upload returned 401 -- attempting second token refresh");
            match refresh().await {
                Ok(Some(fresh)) => upload_with_retry(&fresh, api_url, 1, upload).await,
                Ok(None) => Err(e),
                Err(why) => {
                    log::warn!("Token refresh after upload 401 failed: {why}");
                    Err(e)
                }
            }
        }
        other => other,
    }
}

#[cfg(test)]
mod tests;
