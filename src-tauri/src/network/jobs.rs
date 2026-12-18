use std::time::Duration;

use super::auth;
use super::sse::SSEResultPayload;

/// Why polling a job gave no result.
#[derive(Debug, PartialEq, Eq)]
pub enum JobError {
    /// The server says the job failed (`failed` or `partial`): its `error`
    /// text, German and meant for the user.
    Failed(String),
    /// The job may still be running: the attempts ran out, or the session
    /// ended. Asking again later can still find its result.
    Unfinished(String),
}

impl std::fmt::Display for JobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JobError::Failed(text) | JobError::Unfinished(text) => f.write_str(text),
        }
    }
}

/// Poll the server for a generation job's result.
/// Returns the result once the job completes, or an error if it fails/times out.
///
/// If a poll attempt gets a 401, the token is refreshed via `api_base` before
/// retrying.  This prevents the token from expiring during long poll windows.
///
/// A request that fails on the network, a 5xx or an unreadable body counts as
/// one failed attempt; only a rejected session or a failed job ends the poll
/// early. With 40 attempts the backoff alone adds up to about 19 minutes, plus
/// up to 15 seconds per attempt that hangs until the client timeout.
pub async fn poll_job_result(
    initial_token: &str,
    job_id: &str,
    api_url: Option<&str>,
    api_base: &str,
    max_attempts: u32,
) -> Result<SSEResultPayload, JobError> {
    poll_with_backoff(
        initial_token,
        job_id,
        api_url,
        api_base,
        max_attempts,
        backoff_delay,
    )
    .await
}

/// The ids of the caller's jobs the server still has queued or processing
/// (`GET /generate/incomplete`). A 401 refreshes the token and asks once more.
pub async fn fetch_incomplete(
    token: &str,
    api_url: Option<&str>,
    api_base: &str,
) -> Result<Vec<String>, String> {
    #[derive(serde::Deserialize)]
    struct Incomplete {
        job_id: String,
    }

    let base_url = api_url.unwrap_or_else(|| auth::api_url_for_target(None));
    let url = format!("{}/generate/incomplete", base_url);
    let client = super::client::api_client(Some(Duration::from_secs(15)));
    let get = |token: String| {
        client
            .get(&url)
            .header("Authorization", format!("Bearer {}", token))
            .send()
    };

    let mut response = get(token.to_string())
        .await
        .map_err(|e| format!("incomplete jobs: {}", with_causes(&e)))?;
    if response.status().as_u16() == 401 {
        let session = auth::refresh_session(api_base)
            .await?
            .ok_or("Sitzung abgelaufen. Bitte erneut anmelden.")?;
        response = get(session.access_token)
            .await
            .map_err(|e| format!("incomplete jobs: {}", with_causes(&e)))?;
    }
    super::client::update_required(response.status())?;
    if !response.status().is_success() {
        return Err(format!(
            "incomplete jobs: server returned {}",
            response.status()
        ));
    }
    let jobs: Vec<Incomplete> = response
        .json()
        .await
        .map_err(|e| format!("incomplete jobs: unreadable body: {}", with_causes(&e)))?;
    Ok(jobs.into_iter().map(|job| job.job_id).collect())
}

/// Exponential backoff: 3s, 6s, 12s, ... capped at 30s.
fn backoff_delay(attempt: u32) -> Duration {
    Duration::from_secs(std::cmp::min(3 * (1u64 << attempt.min(4)), 30))
}

/// reqwest's own message is only "error sending request for url (...)"; the
/// reason (refused, reset, timed out, DNS, TLS) sits in the source chain.
fn with_causes(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

async fn poll_with_backoff(
    initial_token: &str,
    job_id: &str,
    api_url: Option<&str>,
    api_base: &str,
    max_attempts: u32,
    backoff: fn(u32) -> Duration,
) -> Result<SSEResultPayload, JobError> {
    let base_url = api_url.unwrap_or_else(|| super::auth::api_url_for_target(None));
    let url = format!("{}/generate/{}/result", base_url, job_id);

    let client = super::client::api_client(Some(Duration::from_secs(15)));

    let mut token = initial_token.to_string();
    let mut last_error = String::from("no attempt was made");

    for attempt in 0..max_attempts {
        let delay = backoff(attempt);
        tokio::time::sleep(delay).await;

        // Every attempt leaves a trace. The 2026-09-03 test saw this recovery
        // twice and the server side showed nothing, which left no way to tell
        // a slow generation from a flapping connection.
        log::info!(
            "Poll attempt {} of {} for job {} (waited {}s)",
            attempt + 1,
            max_attempts,
            job_id,
            delay.as_secs(),
        );

        // A request that never gets an answer is retried like a 5xx. Polling
        // is the recovery from a dropped SSE stream, so the network is often
        // still flapping here: giving up on the first failure lost a result
        // the server had finished minutes earlier.
        let response = match client
            .get(&url)
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
        {
            Ok(response) => response,
            Err(e) => {
                let cause = with_causes(&e);
                log::warn!(
                    "Poll attempt {} failed to reach the server: {}",
                    attempt + 1,
                    cause
                );
                last_error = format!("Poll failed: {}", cause);
                continue;
            }
        };

        // An outdated recorder gets the same answer on every attempt. The job
        // itself may still finish, so its result can be fetched after the update.
        super::client::update_required(response.status()).map_err(JobError::Unfinished)?;

        // Token expired during polling -- refresh and retry this attempt
        if response.status().as_u16() == 401 {
            log::warn!("Poll attempt {} -- token expired, refreshing", attempt + 1);
            match auth::refresh_session(api_base).await {
                Ok(Some(session)) => {
                    token = session.access_token;
                    last_error = String::from("token refreshed after a 401");
                    continue;
                }
                // Only a rejected refresh token means the session is over.
                Ok(None) => {
                    return Err(JobError::Unfinished(
                        "Sitzung abgelaufen. Bitte erneut anmelden.".into(),
                    ));
                }
                // A refresh that failed on the network is as transient as
                // the poll itself: try again on the next attempt.
                Err(e) => {
                    log::warn!("Poll attempt {} -- {}", attempt + 1, e);
                    last_error = e;
                    continue;
                }
            }
        }

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            log::warn!(
                "Poll attempt {} -- server returned {} {}",
                attempt + 1,
                status,
                body
            );
            last_error = format!("server returned {}", status);
            continue;
        }

        // A body cut off mid-transfer, or a proxy's HTML page, is as
        // transient as a failed request.
        let body: serde_json::Value = match response.json().await {
            Ok(body) => body,
            Err(e) => {
                log::warn!("Poll attempt {} -- unreadable body: {}", attempt + 1, e);
                last_error = format!("Poll parse error: {}", with_causes(&e));
                continue;
            }
        };

        let status = body.get("status").and_then(|v| v.as_str()).unwrap_or("");

        match status {
            "completed" => {
                log::info!("Poll: job {} completed on attempt {}", job_id, attempt + 1);
                let enriched = body
                    .get("enriched")
                    .cloned()
                    .and_then(|v| serde_json::from_value(v).ok())
                    .unwrap_or_default();
                let markdown = body
                    .get("markdown")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let job_id = body
                    .get("job_id")
                    .and_then(|v| v.as_str())
                    .map(String::from);

                let pdf_url = body
                    .get("pdf_url")
                    .and_then(|v| v.as_str())
                    .map(String::from);

                let guide_id = body
                    .get("guide_id")
                    .and_then(|v| v.as_str())
                    .map(String::from);

                return Ok(SSEResultPayload {
                    enriched,
                    markdown,
                    job_id,
                    pdf_url,
                    guide_id,
                });
            }
            "processing" => {
                log::info!(
                    "Poll: job {} still processing (attempt {})",
                    job_id,
                    attempt + 1
                );
                last_error = String::from("job still processing");
            }
            "failed" | "partial" => {
                let error = body
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Generation failed on server");
                return Err(JobError::Failed(error.to_string()));
            }
            _ => {
                log::warn!("Poll: unexpected status '{}' for job {}", status, job_id);
                last_error = format!("unexpected status '{}'", status);
            }
        }
    }

    Err(JobError::Unfinished(format!(
        "Generation job {} did not complete after {} poll attempts (last: {})",
        job_id, max_attempts, last_error
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// What the test server does with one incoming connection.
    enum Reply {
        /// Read the request, then close the socket without answering: the
        /// client sees a transport error, as on a flapping network.
        Drop,
        /// Answer 200 with this body.
        Ok(&'static str),
        /// Answer with this status and an empty JSON object.
        Status(u16),
    }

    /// A tiny HTTP server that handles one connection per scripted reply, in
    /// order. A mock crate would be a new dependency for a handful of tests.
    fn serve(replies: Vec<Reply>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for reply in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                }
                match reply {
                    Reply::Drop => drop(stream),
                    Reply::Ok(_) | Reply::Status(_) => {
                        let (code, body) = match reply {
                            Reply::Ok(body) => (200, body),
                            Reply::Status(code) => (code, "{}"),
                            Reply::Drop => unreachable!(),
                        };
                        let response = format!(
                            "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        stream.write_all(response.as_bytes()).unwrap();
                        stream.flush().unwrap();
                    }
                }
            }
        });
        format!("http://{}", addr)
    }

    /// An address nothing listens on: every request is refused.
    fn refused_url() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        format!("http://{}", addr)
    }

    fn no_wait(_attempt: u32) -> Duration {
        Duration::ZERO
    }

    const COMPLETED: &str =
        r##"{"status":"completed","markdown":"# Anleitung","job_id":"job-1","enriched":[]}"##;

    async fn poll(url: &str, max_attempts: u32) -> Result<SSEResultPayload, JobError> {
        poll_with_backoff("token", "job-1", Some(url), url, max_attempts, no_wait).await
    }

    #[tokio::test]
    async fn a_dropped_connection_does_not_end_the_poll() {
        let url = serve(vec![Reply::Drop, Reply::Ok(COMPLETED)]);

        let result = poll(&url, 5).await.expect("the second attempt completes");

        assert_eq!(result.markdown, "# Anleitung");
        assert_eq!(result.job_id.as_deref(), Some("job-1"));
    }

    #[tokio::test]
    async fn a_body_that_is_not_json_does_not_end_the_poll() {
        let url = serve(vec![
            Reply::Ok("<html>Gateway</html>"),
            Reply::Ok(COMPLETED),
        ]);

        let result = poll(&url, 5).await.expect("the second attempt completes");

        assert_eq!(result.markdown, "# Anleitung");
    }

    #[tokio::test]
    async fn an_unreachable_server_fails_after_every_attempt_naming_the_last_error() {
        let url = refused_url();

        let error = poll(&url, 2)
            .await
            .expect_err("nothing ever answers")
            .to_string();

        assert!(error.contains("job-1"), "{error}");
        assert!(error.contains("2 poll attempts"), "{error}");
        assert!(error.contains("error sending request"), "{error}");
        // The reason from the source chain, not only reqwest's summary.
        assert!(error.contains("os error"), "{error}");
    }

    #[tokio::test]
    async fn a_job_still_processing_after_every_attempt_says_so() {
        let processing = r#"{"status":"processing"}"#;
        let url = serve(vec![Reply::Ok(processing), Reply::Ok(processing)]);

        let error = poll(&url, 2).await.expect_err("the job never finishes");
        assert!(matches!(error, JobError::Unfinished(_)), "{error:?}");
        let error = error.to_string();

        assert!(error.ends_with("(last: job still processing)"), "{error}");
    }

    #[tokio::test]
    async fn a_completed_job_names_the_saved_guide() {
        let url = serve(vec![Reply::Ok(
            r##"{"status":"completed","markdown":"# A","guide_id":"g-1","guide_name":"A"}"##,
        )]);

        let result = poll(&url, 1).await.expect("the job completed");

        assert_eq!(result.guide_id.as_deref(), Some("g-1"));
    }

    /// A PII block in hand-off mode is a plain `failed` job; its text is
    /// passed on, never parsed.
    #[tokio::test]
    async fn a_failed_job_ends_the_poll_with_the_servers_text() {
        let url = serve(vec![Reply::Ok(
            r#"{"status":"failed","error":"Personenbezogene Daten erkannt."}"#,
        )]);

        let error = poll(&url, 5).await.expect_err("the job failed");

        assert_eq!(
            error,
            JobError::Failed("Personenbezogene Daten erkannt.".into())
        );
    }

    #[tokio::test]
    async fn the_incomplete_list_gives_the_job_ids() {
        let url = serve(vec![Reply::Ok(
            r#"[{"job_id":"job-1","status":"processing","guide_title":"A","created_at":"2026-12-12T10:00:00Z"},
                {"job_id":"job-2","status":"processing","guide_title":"B","created_at":"2026-12-12T11:00:00Z"}]"#,
        )]);

        let ids = fetch_incomplete("token", Some(&url), &url).await.unwrap();

        assert_eq!(ids, vec!["job-1", "job-2"]);
    }

    #[tokio::test]
    async fn an_empty_incomplete_list_is_no_job() {
        let url = serve(vec![Reply::Ok("[]")]);
        assert_eq!(
            fetch_incomplete("token", Some(&url), &url).await,
            Ok(Vec::new())
        );
    }

    #[tokio::test]
    async fn an_incomplete_list_the_server_refuses_is_an_error() {
        let url = serve(vec![Reply::Status(500)]);
        let error = fetch_incomplete("token", Some(&url), &url)
            .await
            .expect_err("a 500 is no list");
        assert!(error.contains("500"), "{error}");
    }

    #[tokio::test]
    async fn an_unreadable_incomplete_list_is_an_error() {
        let url = serve(vec![Reply::Ok("<html>Gateway</html>")]);
        assert!(fetch_incomplete("token", Some(&url), &url).await.is_err());
    }

    #[test]
    fn backoff_doubles_from_three_seconds_and_stops_at_thirty() {
        let secs: Vec<u64> = (0..7).map(|a| backoff_delay(a).as_secs()).collect();
        assert_eq!(secs, vec![3, 6, 12, 24, 30, 30, 30]);
    }
}
