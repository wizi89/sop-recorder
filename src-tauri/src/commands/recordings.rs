//! The recordings screen's list (ADR-0007 point 3): every recording file in the
//! data folder, newest Start first. Each file is opened through `store::open`,
//! so a file of an older schema is migrated as on any open; a file from a newer
//! app is left untouched, and one that cannot be read is listed as broken.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::commands::review_file::job_runs;
use crate::output::job::JobState;
use crate::store::{self, read};

/// Where a recording stands on the recordings screen. The page shows it in
/// German through `t()`.
#[derive(serde::Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ListState {
    /// No job, or its last job neither runs nor failed and it was never generated.
    /// Not the glossary's unfinished recording, which also covers `Processing`
    /// and a never-generated `Failed`.
    NotSent,
    /// Its latest job runs (`review_file::job_runs`).
    Processing,
    /// Its latest job failed, even when an earlier one generated it.
    Failed,
    /// Generated once, and its latest job neither runs nor failed.
    Done,
}

/// One recording file. A file from a newer app (`too_new`) or one that cannot
/// be read (`broken`) has only its id and size.
#[derive(serde::Serialize, Debug)]
pub struct RecordingEntry {
    pub id: String,
    pub title: Option<String>,
    pub started_at: Option<String>,
    pub stopped_at: Option<String>,
    /// Start plus the last step's time; `None` without steps.
    pub last_step_at: Option<String>,
    pub step_count: usize,
    /// The file plus a leftover `-journal`.
    pub bytes: u64,
    pub state: ListState,
    pub job_state: Option<JobState>,
    /// The latest job's server text (a failed job's error).
    pub server_text: Option<String>,
    pub generated: bool,
    /// The guide folder, only while it is still a folder.
    pub guide_folder: Option<PathBuf>,
    pub too_new: bool,
    pub broken: bool,
}

#[derive(serde::Serialize, Debug)]
pub struct RecordingList {
    pub recordings: Vec<RecordingEntry>,
    pub count: usize,
    pub total_bytes: u64,
}

/// The size of `file` plus its leftover `-journal`, if any.
fn size_on_disk(file: &Path) -> u64 {
    let mut journal = file.as_os_str().to_owned();
    journal.push("-journal");
    [file, Path::new(&journal)]
        .iter()
        .filter_map(|f| std::fs::metadata(f).ok())
        .map(|m| m.len())
        .sum()
}

fn state_of(job: Option<&store::Job>, generated: bool, now: SystemTime) -> ListState {
    if job_runs(job, now) {
        return ListState::Processing;
    }
    match job.map(|j| j.state) {
        Some(JobState::Failed) => ListState::Failed,
        _ if generated => ListState::Done,
        _ => ListState::NotSent,
    }
}

/// Start plus `seconds`, in Start's own offset; `None` if Start is not RFC 3339
/// or the sum is out of range (a damaged step time must not fail the list).
fn plus_seconds(started_at: &str, seconds: f64) -> Option<String> {
    let start = chrono::DateTime::parse_from_rfc3339(started_at).ok()?;
    let delta = chrono::TimeDelta::try_milliseconds((seconds * 1000.0).round() as i64)?;
    let end = start.checked_add_signed(delta)?;
    Some(end.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, false))
}

/// An entry with only the id and size, for a file whose rows are not read.
fn bare(id: String, bytes: u64, too_new: bool, broken: bool) -> RecordingEntry {
    RecordingEntry {
        id,
        title: None,
        started_at: None,
        stopped_at: None,
        last_step_at: None,
        step_count: 0,
        bytes,
        state: ListState::NotSent,
        job_state: None,
        server_text: None,
        generated: false,
        guide_folder: None,
        too_new,
        broken,
    }
}

/// The entry for recording `id` at `file`; `None` when Start never wrote its
/// row. The file exists, so `store::open` creates nothing.
fn entry(data_dir: &Path, id: String, file: &Path) -> Result<Option<RecordingEntry>, String> {
    let bytes = size_on_disk(file);
    let conn = match store::open(data_dir, &id) {
        Err(store::Error::TooNew) => return Ok(Some(bare(id, bytes, true, false))),
        other => other.map_err(|e| e.to_string())?,
    };
    let Some(recording) = read::recording(&conn).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let steps = read::steps(&conn).map_err(|e| e.to_string())?;
    let job = read::job(&conn).map_err(|e| e.to_string())?;
    let job_state = job.as_ref().map(|j| j.state);
    Ok(Some(RecordingEntry {
        id,
        last_step_at: steps
            .last()
            .and_then(|s| plus_seconds(&recording.started_at, s.timestamp_seconds)),
        step_count: steps.len(),
        bytes,
        state: state_of(job.as_ref(), recording.generated, SystemTime::now()),
        job_state,
        server_text: job.and_then(|j| j.server_text),
        generated: recording.generated,
        guide_folder: recording
            .guide_folder
            .map(PathBuf::from)
            .filter(|p| p.is_dir()),
        too_new: false,
        broken: false,
        title: Some(recording.title),
        started_at: Some(recording.started_at),
        stopped_at: recording.stopped_at,
    }))
}

/// Sort key: Start as an instant; a file from a newer app, a broken file, or
/// a Start that does not parse, sorts last.
fn started(entry: &RecordingEntry) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    chrono::DateTime::parse_from_rfc3339(entry.started_at.as_deref()?).ok()
}

pub(crate) fn list_in(data_dir: &Path) -> Result<RecordingList, String> {
    list_entries(data_dir, true)
}

/// `list_in`; `log_broken: false` leaves out the per-file line for a broken
/// file, which names its id (retention logs only its count).
pub(crate) fn list_entries(data_dir: &Path, log_broken: bool) -> Result<RecordingList, String> {
    let dir = data_dir.join(store::DIR);
    let files = match std::fs::read_dir(&dir) {
        Ok(files) => files,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(RecordingList {
                recordings: Vec::new(),
                count: 0,
                total_bytes: 0,
            })
        }
        Err(e) => return Err(format!("Die Aufnahmen konnten nicht gelesen werden: {e}")),
    };
    let mut recordings = Vec::new();
    for file in files {
        let path = file.map_err(|e| e.to_string())?.path();
        let Some(stem) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".sqlite"))
        else {
            continue;
        };
        // Only the name `store::path` gives the id, so the file opened is this one.
        let Ok(id) = uuid::Uuid::parse_str(stem) else {
            continue;
        };
        let id = id.to_string();
        if id != stem || !path.is_file() {
            continue;
        }
        match entry(data_dir, id.clone(), &path) {
            Ok(Some(entry)) => recordings.push(entry),
            Ok(None) => {}
            // Still on disk with its screenshots, so the user can see and delete it.
            Err(e) => {
                if log_broken {
                    log::warn!("recordings: {stem} cannot be read: {e}");
                }
                recordings.push(bare(id, size_on_disk(&path), false, true));
            }
        }
    }
    recordings.sort_by_key(|e| std::cmp::Reverse(started(e)));
    Ok(RecordingList {
        count: recordings.len(),
        total_bytes: recordings.iter().map(|e| e.bytes).sum(),
        recordings,
    })
}

/// Every recording file, newest Start first, with their count and total size.
/// The page polls it, as `JobList` polls the jobs.
#[tauri::command]
pub async fn list_recordings(app: tauri::AppHandle) -> Result<RecordingList, String> {
    list_in(&super::review_file::data_dir(&app)?)
}

pub(crate) mod retention;

#[cfg(test)]
mod tests;
