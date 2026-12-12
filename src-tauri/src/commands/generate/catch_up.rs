//! Catch-up on start: a job handed off before the app was closed has no task
//! following it any more, and its `job.json` still says `queued` or
//! `processing`. Each such job is followed again; one the server no longer
//! runs gets a single `/result` call that saves the guide or the failure.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::State;

use crate::commands::auth::SessionCache;
use crate::network::jobs;
use crate::output::job::{self, Job, JobState};

use super::handoff::{self, POLL_ATTEMPTS};

static CAUGHT_UP: AtomicBool = AtomicBool::new(false);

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
    let jobs = job::list_jobs(
        &base,
        std::time::SystemTime::now(),
        crate::commands::recording::UNFINISHED_MAX_AGE,
    );
    let incomplete = jobs::fetch_incomplete(&token, api_url.as_deref(), api_base)
        .await
        .inspect_err(|e| log::warn!("catch-up: following every job, no list: {e}"))
        .ok();
    for (dir, job_id, attempts) in plan(jobs, incomplete.as_deref()) {
        log::info!("catch-up: job {job_id}, {attempts} attempt(s)");
        handoff::follow(
            dir,
            job_id,
            token.clone(),
            api_url.clone(),
            api_base,
            web_base,
            attempts,
        );
    }
    Ok(())
}

/// Which jobs to follow, and for how many poll attempts: a job the server
/// lists as incomplete (or every job, when the list could not be fetched) is
/// followed as long as a fresh hand-off; any other one is asked once.
fn plan(jobs: Vec<(PathBuf, Job)>, incomplete: Option<&[String]>) -> Vec<(PathBuf, String, u32)> {
    jobs.into_iter()
        .filter(|(_, job)| matches!(job.state, JobState::Queued | JobState::Processing))
        .map(|(dir, job)| {
            let running = incomplete.is_none_or(|ids| ids.contains(&job.job_id));
            let attempts = if running { POLL_ATTEMPTS } else { 1 };
            (dir, job.job_id, attempts)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str, state: JobState) -> (PathBuf, Job) {
        let job = Job {
            job_id: id.into(),
            guide_title: "Rechnung buchen".into(),
            created_at: "2026-12-12T10:00:00Z".into(),
            state,
            error: None,
        };
        (PathBuf::from(id), job)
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
                ("running".into(), "running".into(), POLL_ATTEMPTS),
                ("ended".into(), "ended".into(), 1),
                ("queued".into(), "queued".into(), POLL_ATTEMPTS),
            ]
        );
    }

    #[test]
    fn without_the_list_every_live_job_is_followed() {
        let planned = plan(vec![job("a", JobState::Processing)], None);
        assert_eq!(planned, vec![("a".into(), "a".into(), POLL_ATTEMPTS)]);
    }

    #[test]
    fn a_completed_or_failed_job_is_left_alone() {
        let jobs = vec![
            job("done", JobState::Completed),
            job("bad", JobState::Failed),
        ];
        assert!(plan(jobs, None).is_empty());
        let jobs = vec![
            job("done", JobState::Completed),
            job("bad", JobState::Failed),
        ];
        assert!(plan(jobs, Some(&ids(&["done", "bad"]))).is_empty());
    }
}
