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

/// Upload audio + screenshots to the generation endpoint, asking for
/// asynchronous generation (`Prefer: respond-async`).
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
) -> Result<Accepted, String> {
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
        .header("Prefer", "respond-async")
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

    if status == reqwest::StatusCode::ACCEPTED {
        let body: serde_json::Value = response.json().await.unwrap_or_default();
        return match body["job_id"].as_str().filter(|id| !id.is_empty()) {
            Some(job_id) => Ok(Accepted::HandedOff {
                job_id: job_id.to_string(),
            }),
            None => Err(format!("{NO_JOB_ID} {body}")),
        };
    }
    Ok(Accepted::Stream(response))
}

/// A 202 whose body names no job: the server queued one all the same.
const NO_JOB_ID: &str = "Server accepted the upload without a job id (202):";

/// 429, 5xx and network errors are worth another attempt. Other 4xx are not,
/// and 401 goes back at once so the caller can refresh the token and retry. A
/// 202 without a job id is not: the server queued a job, and sending the
/// recording again would queue a second.
fn is_retryable(error: &str) -> bool {
    !(error.contains("(401)")
        || (error.contains("(4") && !error.contains("(429)"))
        || error.starts_with(NO_JOB_ID))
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
) -> Result<Accepted, String> {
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

                if !is_retryable(&e) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    /// Answers one request with `status` and `body`, and hands back the
    /// request's header lines. Reads the whole body first, so the client
    /// never sees a reset mid-upload.
    fn serve_once(
        status: &'static str,
        content_type: &'static str,
        body: &'static str,
    ) -> (String, mpsc::Receiver<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut headers = Vec::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                headers.push(line.trim_end().to_ascii_lowercase());
            }
            let length: usize = headers
                .iter()
                .find_map(|h| h.strip_prefix("content-length: "))
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            let mut sink = vec![0; length];
            reader.read_exact(&mut sink).unwrap();
            let _ = tx.send(headers);
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
        });
        (format!("http://{addr}"), rx)
    }

    async fn upload(url: &str) -> Result<Accepted, String> {
        let dir = tempfile::tempdir().unwrap();
        let audio = dir.path().join("recording.wav");
        std::fs::write(&audio, b"RIFF").unwrap();
        let shots = [UploadScreenshot {
            order: 1,
            path: dir.path().join("step_01.png"),
            bytes: b"png".to_vec(),
        }];
        upload_multipart(
            "token",
            &audio,
            &shots,
            "Rechnung buchen",
            Some(url),
            false,
            1,
            "model",
            None,
            None,
        )
        .await
    }

    #[tokio::test]
    async fn a_202_hands_the_recording_off() {
        let (url, headers) = serve_once(
            "202 Accepted",
            "application/json",
            r#"{"job_id":"job-7","status":"processing"}"#,
        );

        let accepted = upload(&url).await.expect("the upload is accepted");

        assert!(
            matches!(&accepted, Accepted::HandedOff { job_id } if job_id == "job-7"),
            "{accepted:?}"
        );
        let headers = headers.recv().unwrap();
        assert!(
            headers.contains(&"prefer: respond-async".to_string()),
            "{headers:?}"
        );
    }

    /// A server that ignores the header streams, as before.
    #[tokio::test]
    async fn any_other_2xx_is_the_sse_stream() {
        let (url, _) = serve_once(
            "200 OK",
            "text/event-stream",
            "event: status\ndata: {\"message\":\"x\"}\n\n",
        );

        let accepted = upload(&url).await.expect("the upload is accepted");

        assert!(matches!(accepted, Accepted::Stream(_)), "{accepted:?}");
    }

    /// The server queued a job, so sending the recording again would make a
    /// second one; without its id the app cannot follow it either.
    #[tokio::test]
    async fn a_202_without_a_job_id_is_an_error_that_is_not_retried() {
        let (url, _) = serve_once("202 Accepted", "application/json", "{}");

        let error = upload(&url).await.expect_err("no job id");

        assert!(!is_retryable(&error), "{error}");
    }
}
