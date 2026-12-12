//! The Windows notification at the end of a handed-off job: "Anleitung
//! fertig" with a click that opens the guide in the web app, or "Anleitung
//! fehlgeschlagen" with the server's text.

use crate::output::job::{Job, JobState};

/// What the notification says, and the page a click opens.
#[derive(Debug, PartialEq)]
pub(super) struct Notice {
    pub title: String,
    pub body: Option<String>,
    pub url: Option<String>,
}

/// The notification for a job that ended; none for one that still runs.
/// A completed job without a `guide_id` (an older server) gets no click target.
pub(super) fn notice(job: &Job, guide_id: Option<&str>, web_base: &str) -> Option<Notice> {
    match job.state {
        JobState::Completed => Some(Notice {
            title: format!("Anleitung fertig: {}", job.guide_title),
            body: None,
            url: guide_id
                .map(|id| format!("{}/chat?guideId={}", web_base.trim_end_matches('/'), id)),
        }),
        JobState::Failed => Some(Notice {
            title: format!("Anleitung fehlgeschlagen: {}", job.guide_title),
            body: job.error.clone(),
            url: None,
        }),
        JobState::Queued | JobState::Processing => None,
    }
}

/// Show the notice as a Windows toast. A click opens its URL in the browser
/// while the app runs; after the app has closed, a click does nothing.
#[cfg(windows)]
pub(super) fn show(notice: Notice) {
    use tauri_winrt_notification::Toast;

    let mut toast = Toast::new("com.cogniclone.recorder").title(&notice.title);
    if let Some(body) = &notice.body {
        toast = toast.text1(body);
    }
    if let Some(url) = notice.url {
        toast = toast.on_activated(move |_| {
            if let Err(e) = tauri_plugin_opener::open_url(&url, None::<&str>) {
                log::warn!("notify: guide not opened: {e}");
            }
            Ok(())
        });
    }
    if let Err(e) = toast.show() {
        log::warn!("notify: toast not shown: {e}");
    }
}

/// Only the Windows app shows a notification.
#[cfg(not(windows))]
pub(super) fn show(notice: Notice) {
    log::info!("notify: {} (no toast on this platform)", notice.title);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(state: JobState, error: Option<&str>) -> Job {
        Job {
            job_id: "job-1".into(),
            guide_title: "Rechnung buchen".into(),
            created_at: "2026-12-12T10:00:00Z".into(),
            state,
            error: error.map(String::from),
        }
    }

    #[test]
    fn a_completed_job_opens_the_guide_in_the_web_app() {
        let n = notice(
            &job(JobState::Completed, None),
            Some("g-1"),
            "https://app.example/",
        );
        assert_eq!(
            n,
            Some(Notice {
                title: "Anleitung fertig: Rechnung buchen".into(),
                body: None,
                url: Some("https://app.example/chat?guideId=g-1".into()),
            })
        );
    }

    #[test]
    fn a_completed_job_without_a_guide_id_has_no_click_target() {
        let n = notice(&job(JobState::Completed, None), None, "https://app.example").unwrap();
        assert_eq!(n.url, None);
    }

    #[test]
    fn a_failed_job_shows_the_servers_text() {
        let text = "Personenbezogene Daten erkannt. Erzeugung abgebrochen.";
        let n = notice(
            &job(JobState::Failed, Some(text)),
            None,
            "https://app.example",
        );
        assert_eq!(
            n,
            Some(Notice {
                title: "Anleitung fehlgeschlagen: Rechnung buchen".into(),
                body: Some(text.into()),
                url: None,
            })
        );
    }

    #[test]
    fn a_job_that_still_runs_has_no_notification() {
        for state in [JobState::Queued, JobState::Processing] {
            assert_eq!(notice(&job(state, None), Some("g-1"), "https://a"), None);
        }
    }
}
