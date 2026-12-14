//! The Windows notification at the end of a handed-off job: "Anleitung
//! fertig" with a click that opens the guide in the web app, or "Anleitung
//! fehlgeschlagen" with the server's text.

use crate::output::job::{Job, JobState};

/// What the notification says, and the page a click opens.
#[derive(Debug, PartialEq)]
pub(crate) struct Notice {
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

/// The toast's XML. With a URL, the toast uses protocol activation: Windows
/// itself opens the URL in the default browser on a click, whether on the
/// live toast or in Action Center, and also after the app has closed.
/// Without a URL, a click opens nothing.
#[cfg(any(windows, test))]
fn toast_xml(notice: &Notice) -> String {
    let launch = notice.url.as_deref().map_or(String::new(), |url| {
        format!(r#" activationType="protocol" launch="{}""#, escape(url))
    });
    let body = notice
        .body
        .as_deref()
        .map_or(String::new(), |b| format!("<text>{}</text>", escape(b)));
    format!(
        r#"<toast{launch}><visual><binding template="ToastGeneric"><text>{}</text>{body}</binding></visual></toast>"#,
        escape(&notice.title)
    )
}

#[cfg(any(windows, test))]
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Show the notice as a Windows toast.
#[cfg(windows)]
pub(crate) fn show(notice: Notice) {
    match show_toast(&toast_xml(&notice)) {
        Ok(()) => log::info!("notify: toast shown, link: {}", notice.url.is_some()),
        Err(e) => log::warn!("notify: toast not shown: {e}"),
    }
}

#[cfg(windows)]
fn show_toast(xml: &str) -> windows::core::Result<()> {
    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(xml))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
}

/// The app's AppUserModelID, the one its Start menu shortcut carries.
#[cfg(windows)]
const APP_ID: &str = "com.cogniclone.recorder";

/// Only the Windows app shows a notification.
#[cfg(not(windows))]
pub(crate) fn show(notice: Notice) {
    // Not the title: it names the guide, which a report must never carry.
    log::info!(
        "notify: notice ready, link: {} (no toast on this platform)",
        notice.url.is_some()
    );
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
    fn the_toast_xml_escapes_its_text_and_opens_the_url_by_protocol() {
        let xml = toast_xml(&Notice {
            title: "Anleitung fertig: A & B <\"x\">".into(),
            body: Some("it's".into()),
            url: Some("https://app.example/chat?guideId=g-1&x=1".into()),
        });
        assert_eq!(
            xml,
            "<toast activationType=\"protocol\" launch=\"https://app.example/chat?guideId=g-1&amp;x=1\">\
             <visual><binding template=\"ToastGeneric\">\
             <text>Anleitung fertig: A &amp; B &lt;&quot;x&quot;&gt;</text><text>it&apos;s</text>\
             </binding></visual></toast>"
        );
    }

    #[test]
    fn a_toast_without_a_url_has_no_click_target() {
        let xml = toast_xml(&Notice {
            title: "Anleitung fehlgeschlagen: X".into(),
            body: None,
            url: None,
        });
        assert!(!xml.contains("activationType") && !xml.contains("launch"));
    }

    #[test]
    fn a_job_that_still_runs_has_no_notification() {
        for state in [JobState::Queued, JobState::Processing] {
            assert_eq!(notice(&job(state, None), Some("g-1"), "https://a"), None);
        }
    }
}
