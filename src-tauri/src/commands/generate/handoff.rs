//! A job handed off from an old recording folder before the update (ADR-0007
//! point 4): kept for this release so its guide still lands in that folder.
//! A task polls for the result and saves the guide there; `job.json` records
//! the job. New recordings are recording files (`file_job`).

use std::future::Future;
use std::path::{Path, PathBuf};

use crate::network::jobs::{self, JobError};
use crate::network::{export, sse};
use crate::output::job::{self, JobState};

use super::notify;
use super::save;

/// The backoff caps at 30 s, so this follows a job for about an hour. A job
/// still running after that keeps `state: processing`.
pub(super) const POLL_ATTEMPTS: u32 = 120;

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

/// Save what a job ended in. `completed`: the guide's files go into `dir`
/// and the job is `completed`. `failed`: the server's text is kept. Nothing
/// else in the folder is touched. A job that may still be running is left as
/// it is. Gives the notification for a job that ended here.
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

    /// An old recording folder's state file, from before the update.
    const PENDING: &str = r#"{"guide_title":"Rechnung buchen"}"#;

    /// An old recording folder handed off as job-1.
    fn handed_off() -> tempfile::TempDir {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("recording.wav"), b"RIFF").unwrap();
        fs::write(dir.path().join("pending.json"), PENDING).unwrap();
        let job = job::Job {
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
        // Only the guide and job.json touch an old folder (AC4).
        let pending = fs::read_to_string(dir.path().join("pending.json")).unwrap();
        assert_eq!(pending, PENDING);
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
        assert!(dir.path().join("pending.json").exists());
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
        // A folder handed off again as job-2 before the update, while job-1
        // still ran: job-1 ending must not rewrite job-2's state.
        let dir = handed_off();
        let mut newer = job::read_job(dir.path()).unwrap();
        newer.job_id = "job-2".into();
        job::write_job(dir.path(), &newer).unwrap();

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
}
