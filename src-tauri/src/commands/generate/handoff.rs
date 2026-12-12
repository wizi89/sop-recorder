//! A handed-off upload: the server runs the job while the app is ready for
//! the next recording. A task per job polls for the result and saves the
//! guide into the recording's folder; `job.json` there records the job.

use std::future::Future;
use std::path::{Path, PathBuf};

use crate::network::jobs::{self, JobError};
use crate::network::{export, sse};
use crate::output::job::{self, Job, JobState};
use crate::output::pending;

use super::notify;
use super::save;

/// The backoff caps at 30 s, so this follows a job for about an hour. A job
/// still running after that keeps `state: processing`.
pub(super) const POLL_ATTEMPTS: u32 = 120;

/// Record the job in `dir/job.json` and follow it in the background.
pub(super) fn hand_off(
    dir: &Path,
    job_id: String,
    guide_title: &str,
    token: String,
    api_url: Option<String>,
    api_base: &'static str,
    web_base: &'static str,
) {
    record_job(dir, &job_id, guide_title);
    follow(
        dir.to_path_buf(),
        job_id,
        token,
        api_url,
        api_base,
        web_base,
        POLL_ATTEMPTS,
    );
}

/// Poll the job in `dir` for up to `attempts` in the background, save what
/// it ended in (`finish_job`) and notify the user.
pub(super) fn follow(
    dir: PathBuf,
    job_id: String,
    token: String,
    api_url: Option<String>,
    api_base: &'static str,
    web_base: &'static str,
    attempts: u32,
) {
    tauri::async_runtime::spawn(async move {
        let outcome =
            jobs::poll_job_result(&token, &job_id, api_url.as_deref(), api_base, attempts).await;
        let fetch_pdf = |pdf_url: String| {
            let (dir, token, api_url) = (dir.clone(), token.clone(), api_url.clone());
            async move {
                export::download_pdf(&token, &pdf_url, api_url.as_deref(), api_base, &dir).await
            }
        };
        if let Some(notice) = finish_job(&dir, &job_id, outcome, web_base, fetch_pdf).await {
            notify::show(notice);
        }
    });
}

/// Write the new job, `processing`, before the app is told it can go on, so
/// the startup offer never sends this recording again.
fn record_job(dir: &Path, job_id: &str, guide_title: &str) {
    let job = Job {
        job_id: job_id.to_string(),
        guide_title: guide_title.to_string(),
        created_at: chrono::Utc::now().to_rfc3339(),
        state: JobState::Processing,
        error: None,
    };
    // The server has the job either way; following it is still worth it.
    if let Err(e) = job::write_job(dir, &job) {
        log::error!(
            "generate: job {job_id} not recorded in {}: {e}",
            dir.display()
        );
    }
    log::info!("generate: handed off as job {job_id}");
}

/// Save what a job ended in. `completed`: the guide's files go into `dir`,
/// the job is `completed` and the recording is no longer offered at startup.
/// `failed`: the server's text is kept and the recording stays, to be sent
/// again. A job that may still be running is left as it is. Gives the
/// notification for a job that ended here.
pub(super) async fn finish_job<F, Fut>(
    dir: &Path,
    job_id: &str,
    outcome: Result<sse::SSEResultPayload, JobError>,
    web_base: &str,
    fetch_pdf: F,
) -> Option<notify::Notice>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Result<export::PdfOutcome, String>>,
{
    let Some(mut job) = job::read_job(dir) else {
        log::error!("generate: no readable job.json in {}", dir.display());
        return None;
    };
    if job.job_id != job_id {
        // The folder was handed off again since; job.json is the newer job's.
        log::warn!(
            "generate: job {job_id} ended, {} now owns the folder",
            job.job_id
        );
        return None;
    }
    let mut guide_id = None;
    match outcome {
        Ok(result) => {
            if let Err(e) = save::save_result(&result, dir, fetch_pdf).await {
                // Still `processing`: the guide is on the server, and asking
                // again later can save it.
                log::error!("generate: job {} completed, not saved: {e}", job.job_id);
                return None;
            }
            guide_id = result.guide_id;
            job.state = JobState::Completed;
            pending::clear_pending(dir);
        }
        Err(JobError::Failed(text)) => {
            log::warn!("generate: job {} failed: {text}", job.job_id);
            job.state = JobState::Failed;
            job.error = Some(text);
        }
        Err(JobError::Unfinished(why)) => {
            log::warn!("generate: job {} not finished yet: {why}", job.job_id);
            return None;
        }
    }
    if let Err(e) = job::write_job(dir, &job) {
        log::error!("generate: job {} state not saved: {e}", job.job_id);
    }
    notify::notice(&job, guide_id.as_deref(), web_base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    /// A recording handed off as job-1.
    fn handed_off() -> tempfile::TempDir {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("recording.wav"), b"RIFF").unwrap();
        pending::write_pending(dir.path(), "Rechnung buchen").unwrap();
        let job = Job {
            job_id: "job-1".into(),
            guide_title: "Rechnung buchen".into(),
            created_at: "2026-12-12T10:00:00Z".into(),
            state: JobState::Processing,
            error: None,
        };
        job::write_job(dir.path(), &job).unwrap();
        dir
    }

    fn completed() -> sse::SSEResultPayload {
        sse::SSEResultPayload {
            enriched: Vec::new(),
            markdown: "# Rechnung buchen".into(),
            job_id: Some("job-1".into()),
            pdf_url: Some("/guides/g-1/export/guide.pdf".into()),
            guide_id: Some("g-1".into()),
        }
    }

    const WEB: &str = "https://app.example";

    fn state(dir: &Path) -> (JobState, Option<String>) {
        let job = job::read_job(dir).unwrap();
        (job.state, job.error)
    }

    async fn no_pdf(_: String) -> Result<export::PdfOutcome, String> {
        panic!("no PDF is fetched here")
    }

    #[tokio::test]
    async fn a_completed_job_leaves_the_guide_in_the_folder() {
        let dir = handed_off();
        let pdf_dir = dir.path().to_path_buf();

        finish_job(
            dir.path(),
            "job-1",
            Ok(completed()),
            WEB,
            |pdf_url| async move {
                assert_eq!(pdf_url, "/guides/g-1/export/guide.pdf");
                fs::write(pdf_dir.join("guide.pdf"), b"%PDF").unwrap();
                Ok(export::PdfOutcome::Saved)
            },
        )
        .await;

        let md = fs::read_to_string(dir.path().join("guide.md")).unwrap();
        assert_eq!(md, "# Rechnung buchen");
        assert!(dir.path().join("guide.pdf").exists());
        assert_eq!(state(dir.path()), (JobState::Completed, None));
        assert!(pending::read_pending(dir.path()).is_none());
    }

    #[tokio::test]
    async fn a_failed_pdf_download_still_completes_the_job() {
        let dir = handed_off();

        finish_job(dir.path(), "job-1", Ok(completed()), WEB, |_| async {
            Err("server returned 500".to_string())
        })
        .await;

        assert!(dir.path().join("guide.md").exists());
        assert_eq!(state(dir.path()).0, JobState::Completed);
    }

    #[tokio::test]
    async fn a_failed_job_keeps_the_servers_text_and_the_recording() {
        let dir = handed_off();
        let text = "Personenbezogene Daten erkannt. Erzeugung abgebrochen.";

        finish_job(
            dir.path(),
            "job-1",
            Err(JobError::Failed(text.into())),
            WEB,
            no_pdf,
        )
        .await;

        assert_eq!(
            state(dir.path()),
            (JobState::Failed, Some(text.to_string()))
        );
        assert!(dir.path().join("recording.wav").exists());
        assert!(pending::read_pending(dir.path()).is_some());
    }

    #[tokio::test]
    async fn a_job_that_may_still_run_stays_processing() {
        let dir = handed_off();

        finish_job(
            dir.path(),
            "job-1",
            Err(JobError::Unfinished("120 poll attempts".into())),
            WEB,
            no_pdf,
        )
        .await;

        assert_eq!(state(dir.path()), (JobState::Processing, None));
        assert!(!dir.path().join("guide.md").exists());
    }

    #[tokio::test]
    async fn an_older_job_leaves_a_newer_hand_off_of_the_same_folder_alone() {
        // "Aus Ordner generieren" on a folder whose job-1 still runs hands it
        // off again as job-2; job-1 ending must not rewrite job-2's state.
        let dir = handed_off();
        record_job(dir.path(), "job-2", "Rechnung buchen");

        finish_job(
            dir.path(),
            "job-1",
            Err(JobError::Failed("x".into())),
            WEB,
            no_pdf,
        )
        .await;

        let job = job::read_job(dir.path()).unwrap();
        assert_eq!(
            (job.job_id.as_str(), job.state, job.error),
            ("job-2", JobState::Processing, None)
        );
    }

    #[tokio::test]
    async fn a_completed_job_gives_the_notice_that_opens_the_guide() {
        let dir = handed_off();

        let notice = finish_job(dir.path(), "job-1", Ok(completed()), WEB, |_| async {
            Ok(export::PdfOutcome::Saved)
        })
        .await
        .expect("a notice");

        assert_eq!(notice.title, "Anleitung fertig: Rechnung buchen");
        assert_eq!(
            notice.url.as_deref(),
            Some("https://app.example/chat?guideId=g-1")
        );
    }

    #[tokio::test]
    async fn a_failed_job_gives_the_notice_with_the_servers_text() {
        let dir = handed_off();

        let notice = finish_job(
            dir.path(),
            "job-1",
            Err(JobError::Failed("Zu leise.".into())),
            WEB,
            no_pdf,
        )
        .await
        .expect("a notice");

        assert_eq!(notice.title, "Anleitung fehlgeschlagen: Rechnung buchen");
        assert_eq!(notice.body.as_deref(), Some("Zu leise."));
    }

    #[tokio::test]
    async fn a_job_that_may_still_run_gives_no_notice() {
        let dir = handed_off();

        let notice = finish_job(
            dir.path(),
            "job-1",
            Err(JobError::Unfinished("120 poll attempts".into())),
            WEB,
            no_pdf,
        )
        .await;

        assert_eq!(notice, None);
    }

    #[tokio::test]
    async fn a_completed_job_whose_guide_was_not_saved_gives_no_notice() {
        let dir = handed_off();
        // A folder where guide.md should go: the markdown cannot be saved.
        fs::create_dir_all(dir.path().join("guide.md").join("x")).unwrap();

        let notice = finish_job(dir.path(), "job-1", Ok(completed()), WEB, no_pdf).await;

        assert_eq!(notice, None);
    }

    #[test]
    fn a_handed_off_job_is_recorded_in_the_folder() {
        let dir = tempdir().unwrap();

        record_job(dir.path(), "job-9", "Rechnung buchen");

        let job = job::read_job(dir.path()).unwrap();
        assert_eq!(
            (job.job_id.as_str(), job.guide_title.as_str(), job.state),
            ("job-9", "Rechnung buchen", JobState::Processing)
        );
        assert!(chrono::DateTime::parse_from_rfc3339(&job.created_at).is_ok());
    }
}
