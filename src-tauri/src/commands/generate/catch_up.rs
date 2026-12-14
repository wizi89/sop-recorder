//! Catch-up on start: a job handed off before the app was closed has no task
//! following it any more. Each job still `queued` or `processing` is followed
//! again, whether a recording file records it or, for this release, a
//! `job.json` in an old recording folder; one the server no longer runs gets a
//! single `/result` call that saves the guide or the failure.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use tauri::State;

use crate::commands::auth::SessionCache;
use crate::network::jobs;
use crate::output::job::{self, JobState};

use super::file_job::{self, FileRecording};
use super::handoff::{self, POLL_ATTEMPTS};

static CAUGHT_UP: AtomicBool = AtomicBool::new(false);

/// Where a job's outcome goes: an old recording folder, or the recording
/// file of that id.
#[derive(Debug, Clone, PartialEq)]
enum Target {
    Folder(PathBuf),
    File(String),
}

/// Follow again every job of the last week the app was still following when
/// it closed. Runs once per start; later calls do nothing.
#[tauri::command]
pub async fn catch_up_jobs(
    app: tauri::AppHandle,
    session: State<'_, SessionCache>,
) -> Result<(), String> {
    let token = session
        .access_token
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or("Not logged in")?;
    if CAUGHT_UP.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let api_base = crate::commands::auth::get_api_base(&app);
    let api_url = super::api_url(&app);
    let web_base = super::web_base(&app);
    let base = crate::commands::recording::get_output_dir(&app);
    let now = SystemTime::now();
    let mut targets: Vec<(Target, String, JobState)> =
        job::list_jobs(&base, now, crate::commands::recording::UNFINISHED_MAX_AGE)
            .into_iter()
            .map(|(dir, job)| (Target::Folder(dir), job.job_id, job.state))
            .collect();
    let data_dir = crate::commands::review_file::data_dir(&app)
        .inspect_err(|e| log::warn!("catch-up: no recording files followed: {e}"))
        .ok();
    if let Some(data_dir) = &data_dir {
        targets.extend(
            file_job::list_jobs(data_dir, now)
                .into_iter()
                .map(|(id, job_id)| (Target::File(id), job_id, JobState::Processing)),
        );
    }
    let incomplete = jobs::fetch_incomplete(&token, api_url.as_deref(), api_base)
        .await
        .inspect_err(|e| log::warn!("catch-up: following every job, no list: {e}"))
        .ok();
    for (target, job_id, attempts) in plan(targets, incomplete.as_deref()) {
        log::info!("catch-up: job {job_id}, {attempts} attempt(s)");
        let (token, api_url) = (token.clone(), api_url.clone());
        match target {
            Target::Folder(dir) => {
                handoff::follow(dir, job_id, token, api_url, api_base, web_base, attempts)
            }
            Target::File(id) => {
                // Only listed when there is a data folder.
                let Some(data_dir) = data_dir.clone() else {
                    continue;
                };
                let rec = FileRecording {
                    data_dir,
                    id,
                    output_dir: base.clone(),
                };
                file_job::follow(rec, job_id, token, api_url, api_base, web_base, attempts)
            }
        }
    }
    Ok(())
}

/// Which jobs to follow, and for how many poll attempts: a job the server
/// lists as incomplete (or every job, when the list could not be fetched) is
/// followed as long as a fresh hand-off; any other one is asked once.
fn plan(
    jobs: Vec<(Target, String, JobState)>,
    incomplete: Option<&[String]>,
) -> Vec<(Target, String, u32)> {
    jobs.into_iter()
        .filter(|(_, _, state)| matches!(state, JobState::Queued | JobState::Processing))
        .map(|(target, job_id, _)| {
            let running = incomplete.is_none_or(|ids| ids.contains(&job_id));
            let attempts = if running { POLL_ATTEMPTS } else { 1 };
            (target, job_id, attempts)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str, state: JobState) -> (Target, String, JobState) {
        (Target::Folder(PathBuf::from(id)), id.into(), state)
    }

    fn folder(id: &str) -> Target {
        Target::Folder(PathBuf::from(id))
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_job_still_on_the_server_is_followed_and_a_finished_one_asked_once() {
        let jobs = vec![
            job("running", JobState::Processing),
            job("ended", JobState::Processing),
            job("queued", JobState::Queued),
        ];

        let planned = plan(jobs, Some(&ids(&["running", "queued"])));

        assert_eq!(
            planned,
            vec![
                (folder("running"), "running".into(), POLL_ATTEMPTS),
                (folder("ended"), "ended".into(), 1),
                (folder("queued"), "queued".into(), POLL_ATTEMPTS),
            ]
        );
    }

    #[test]
    fn without_the_list_every_live_job_is_followed() {
        let planned = plan(vec![job("a", JobState::Processing)], None);
        assert_eq!(planned, vec![(folder("a"), "a".into(), POLL_ATTEMPTS)]);
    }

    #[test]
    fn a_completed_or_failed_job_is_left_alone() {
        let jobs = || {
            vec![
                job("done", JobState::Completed),
                job("bad", JobState::Failed),
            ]
        };
        assert!(plan(jobs(), None).is_empty());
        assert!(plan(jobs(), Some(&ids(&["done", "bad"]))).is_empty());
    }

    #[test]
    fn a_recording_file_and_an_old_folder_are_followed_side_by_side() {
        let file = Target::File("0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09".into());
        let jobs = vec![
            job("folder-job", JobState::Processing),
            (file.clone(), "file-job".into(), JobState::Processing),
        ];

        let planned = plan(jobs, Some(&ids(&["file-job"])));

        assert_eq!(
            planned,
            vec![
                (folder("folder-job"), "folder-job".into(), 1),
                (file, "file-job".into(), POLL_ATTEMPTS),
            ]
        );
    }
}
