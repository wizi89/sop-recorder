//! The one HTTP client builder for API requests. Every request names the
//! recorder version, so the server can ask an outdated recorder to update.

use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, USER_AGENT};
use reqwest::StatusCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Shown when the API answers 426: this recorder is too old to talk to it.
pub const UPDATE_REQUIRED: &str = "Bitte aktualisiere den Recorder auf die neueste Version.";

/// A client whose requests carry `X-Recorder-Version` and
/// `User-Agent: CogniClone-Recorder/<version>`, and nothing else about the
/// machine. `timeout` caps each whole request; `None` keeps reqwest's default.
pub fn api_client(timeout: Option<Duration>) -> reqwest::Client {
    let mut headers = HeaderMap::new();
    headers.insert("X-Recorder-Version", HeaderValue::from_static(VERSION));
    headers.insert(
        USER_AGENT,
        HeaderValue::from_str(&format!("CogniClone-Recorder/{VERSION}"))
            .expect("the version is a valid header value"),
    );
    let mut builder = reqwest::Client::builder().default_headers(headers);
    if let Some(timeout) = timeout {
        builder = builder.timeout(timeout);
    }
    builder
        .build()
        .expect("a client with constant headers builds")
}

/// `Err(UPDATE_REQUIRED)` when the API answered 426 Upgrade Required.
pub fn update_required(status: StatusCode) -> Result<(), String> {
    if status == StatusCode::UPGRADE_REQUIRED {
        return Err(UPDATE_REQUIRED.to_string());
    }
    Ok(())
}
