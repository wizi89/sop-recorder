//! Retention (ADR-0007 point 3): a recording that was never generated goes 30
//! days after its retention start. Generated recordings and files from a newer app
//! stay; the busy ones (job runs, being recorded, under review) are skipped.

use std::path::Path;
use std::time::{Duration, SystemTime};

use super::{list_entries, RecordingEntry};
use tauri::Manager;

use crate::commands::review_file::{self, delete_unless_job_may_run};
use crate::state::AppState;
use crate::store;

/// How long an unfinished recording stays after its retention start.
pub(crate) const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// How often the sweep runs while the app runs.
pub(crate) const INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// When the recording's 30 days start (ADR-0007 point 3): Stop, else Start
/// plus the last step, else Start; for a broken file, its modification time,
/// but only when the file is corrupt. `None` keeps the recording: a time that
/// cannot be read, or a broken file that may still be a recording (a lock, an
/// I/O error, a failed migration), which the next sweep tries again.
fn retention_start(data_dir: &Path, entry: &RecordingEntry) -> Option<SystemTime> {
    if entry.broken {
        if !store::is_corrupt(data_dir, &entry.id) {
            return None;
        }
        let file = store::path(data_dir, &entry.id).ok()?;
        return std::fs::metadata(file).ok()?.modified().ok();
    }
    let at = entry
        .stopped_at
        .as_deref()
        .or(entry.last_step_at.as_deref())
        .or(entry.started_at.as_deref())?;
    Some(chrono::DateTime::parse_from_rfc3339(at).ok()?.into())
}

/// Deletes every due recording in `data_dir` not `busy`; returns how many went.
/// `busy` names the one being recorded and the one under review, asked last,
/// just before the deletion; a running job is refused by
/// `delete_unless_job_may_run`, on the same job check the user's deletion uses.
/// Logs only the count, never a title or an id.
pub(crate) fn sweep(data_dir: &Path, now: SystemTime, busy: impl Fn(&str) -> bool) -> usize {
    let list = match list_entries(data_dir, false) {
        Ok(list) => list,
        Err(e) => {
            log::warn!("retention: recordings cannot be read: {e}");
            return 0;
        }
    };
    let deleted = list
        .recordings
        .iter()
        .filter(|e| !e.too_new && !e.generated)
        .filter(|e| retention_start(data_dir, e).is_some_and(|start| now >= start + MAX_AGE))
        .filter(|e| !busy(&e.id))
        .filter(|e| delete_unless_job_may_run(data_dir, &e.id, e.broken).is_ok())
        .count();
    log::info!("retention: {deleted} recordings deleted");
    deleted
}

/// Runs the sweep once now and then every `INTERVAL`, off the main thread
/// (file I/O and SQLite). Called from `setup`.
pub(crate) fn spawn(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut every = tokio::time::interval(INTERVAL);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            every.tick().await; // The first tick is at once.
            let app = app.clone();
            let swept = tauri::async_runtime::spawn_blocking(move || {
                let Ok(dir) = review_file::data_dir(&app) else {
                    return;
                };
                let state = app.state::<AppState>();
                sweep(&dir, SystemTime::now(), |id| {
                    review_file::being_recorded(&state, id) || review_file::under_review(&state, id)
                });
            });
            if let Err(e) = swept.await {
                log::warn!("retention: sweep failed: {e}");
            }
        }
    });
}

#[cfg(test)]
mod tests;
