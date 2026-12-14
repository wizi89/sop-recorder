//! The review screen on a recording file (ADR-0007): the reads and edits
//! before upload (review-redaction D5), addressed by the recording's id and a
//! step number.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tauri::{Manager, State};

use crate::capture::screenshot::PixelBox;
use crate::capture::unrecorded::Visit;
use crate::output::step_meta::{CaptureScope, PasswordCheck};

use crate::output::job::JobState;
use crate::state::{AppState, RecordingStatus};
use crate::store::{self, read, Boxes, Msg, Writer};

#[derive(serde::Serialize, Debug)]
pub struct LoadedRedactions {
    /// Boxes per step number (JSON object keys are the numbers as strings).
    pub steps: Boxes,
    pub leftover_steps: Vec<u32>,
    /// Set when the boxes cannot be read; `steps` is then empty and the
    /// review screen offers only the reset.
    pub unreadable: Option<String>,
}

/// A read or an edit of a recording that is no longer there.
pub(crate) const GONE: &str = "Diese Aufnahme gibt es nicht mehr.";

/// A review, an edit or a deletion while the recording is recorded or stopped.
pub(crate) const STILL_RECORDING: &str = "Die Aufnahme läuft noch.";

/// A review, an edit or a deletion while the recording's job runs.
pub(crate) const JOB_RUNS: &str = "Die Anleitung wird gerade erzeugt.";

/// A deletion of the recording open on the review screen while it is sent.
pub(crate) const SENDING: &str = "Die Aufnahme wird gerade gesendet.";

/// How far ahead of `now` a hand-off may lie and still count as fresh: a
/// clock moved back must never lock a recording.
const CLOCK_SKEW: Duration = Duration::from_secs(60 * 60);

/// The job runs as far as the app knows: `queued` or `processing`, not
/// `ended`, and handed off within `JOB_MAX_AGE` before `now` (or at
/// most `CLOCK_SKEW` after it). The same set the catch-up follows, so a job
/// the server forgot, or one whose guide was generated but not saved, never
/// locks the recording for good. `generated` is sticky and plays no part: a
/// recording sent again runs while its new job does.
pub(crate) fn job_runs(job: Option<&store::Job>, now: SystemTime) -> bool {
    let Some(job) = job else { return false };
    let Ok(created) = chrono::DateTime::parse_from_rfc3339(&job.created_at) else {
        return false;
    };
    let fresh = match now.duration_since(created.into()) {
        Ok(age) => age <= crate::commands::recording::JOB_MAX_AGE,
        Err(ahead) => ahead.duration() <= CLOCK_SKEW,
    };
    matches!(job.state, JobState::Queued | JobState::Processing) && !job.ended && fresh
}

/// Whether the recording's job runs; `None` when its file cannot be opened
/// or its job cannot be read (gone, a lock, an I/O error).
fn job_runs_in(data_dir: &Path, id: &str) -> Option<bool> {
    let conn = open_existing(data_dir, id).ok()?;
    let job = read::job(&conn).ok()?;
    Some(job_runs(job.as_ref(), SystemTime::now()))
}

/// Refused while the recording's job runs. A file that is gone or cannot be
/// read refuses nothing here; the read or edit itself says why it fails.
fn refuse_while_job_runs(data_dir: &Path, id: &str) -> Result<(), String> {
    if job_runs_in(data_dir, id) == Some(true) {
        return Err(JOB_RUNS.into());
    }
    Ok(())
}

/// One step, as the review screen marks it (privacy-capture D7).
#[derive(serde::Serialize, Debug)]
pub struct RecordingStep {
    pub step: u32,
    pub capture_scope: CaptureScope,
    pub password_check: PasswordCheck,
    pub window_list_partial: bool,
    pub timestamp_seconds: f64,
}

/// The recording `id` in `data_dir`, opened only if its file is there:
/// `store::open` would create a missing one.
pub(crate) fn open_existing(data_dir: &Path, id: &str) -> Result<rusqlite::Connection, String> {
    let path = store::path(data_dir, id).map_err(|e| e.to_string())?;
    if !path.is_file() {
        return Err(GONE.into());
    }
    store::open(data_dir, id).map_err(|e| e.to_string())
}

/// Write `msg` in one transaction, through a writer of its own.
fn write(data_dir: &Path, id: &str, msg: Msg) -> Result<(), String> {
    let conn = open_existing(data_dir, id)?;
    let writer = Writer::spawn(conn).map_err(|e| e.to_string())?;
    writer.write(msg).map_err(|e| e.to_string())
}

fn steps_in(data_dir: &Path, id: &str) -> Result<Vec<RecordingStep>, String> {
    let conn = open_existing(data_dir, id)?;
    let steps = read::steps(&conn).map_err(|e| e.to_string())?;
    Ok(steps
        .into_iter()
        .map(|m| RecordingStep {
            step: m.order,
            capture_scope: m.capture_scope,
            password_check: m.password_check,
            window_list_partial: m.window_list_partial,
            timestamp_seconds: m.timestamp_seconds,
        })
        .collect())
}

fn screenshot_in(data_dir: &Path, id: &str, step: u32) -> Result<Vec<u8>, String> {
    let conn = open_existing(data_dir, id)?;
    read::screenshot(&conn, step)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| store::Error::NoStep.to_string())
}

fn unrecorded_in(data_dir: &Path, id: &str) -> Result<Vec<Visit>, String> {
    let conn = open_existing(data_dir, id)?;
    read::unrecorded(&conn).map_err(|e| e.to_string())
}

/// A step deletion is one transaction, so no step is ever left part way:
/// `leftover_steps` stays empty. Rows that cannot be read set `unreadable`,
/// and the screen offers only the reset, as for a folder (ADR-0003).
fn boxes_in(data_dir: &Path, id: &str) -> Result<LoadedRedactions, String> {
    let conn = open_existing(data_dir, id)?;
    let read_all = || -> Result<Boxes, store::Error> {
        let mut out = Boxes::new();
        for meta in read::steps(&conn)? {
            let boxes = read::boxes(&conn, meta.order)?;
            if !boxes.is_empty() {
                out.insert(meta.order, boxes);
            }
        }
        Ok(out)
    };
    Ok(match read_all() {
        Ok(steps) => LoadedRedactions {
            steps,
            leftover_steps: Vec::new(),
            unreadable: None,
        },
        Err(e) => LoadedRedactions {
            steps: Boxes::new(),
            leftover_steps: Vec::new(),
            unreadable: Some(e.to_string()),
        },
    })
}

fn save_boxes_in(
    data_dir: &Path,
    id: &str,
    step: u32,
    boxes: Vec<PixelBox>,
) -> Result<Vec<PixelBox>, String> {
    write(data_dir, id, Msg::Boxes { step, boxes })?;
    let conn = open_existing(data_dir, id)?;
    read::boxes(&conn, step).map_err(|e| e.to_string())
}

fn reset_boxes_in(data_dir: &Path, id: &str) -> Result<(), String> {
    write(data_dir, id, Msg::ResetBoxes)
}

/// The step and its boxes go in one transaction (the boxes by the foreign
/// key's cascade); the other steps keep their numbers.
fn delete_step_in(data_dir: &Path, id: &str, step: u32) -> Result<(), String> {
    write(data_dir, id, Msg::DeleteStep(step))?;
    log::info!("review: step {step} deleted from recording {id}");
    Ok(())
}

/// "Verwerfen": the file and its `-journal` go for good. Already gone counts
/// as deleted. Logs nothing: retention logs only its count.
fn delete_recording_in(data_dir: &Path, id: &str) -> Result<(), String> {
    let path = store::path(data_dir, id).map_err(|e| e.to_string())?;
    let mut journal = path.clone().into_os_string();
    journal.push("-journal");
    for file in [path.clone(), journal.into()] {
        match std::fs::remove_file(&file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Die Aufnahme konnte nicht gelöscht werden: {e}")),
        }
    }
    Ok(())
}

pub(crate) fn data_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map_err(|e| format!("No data folder: {e}"))
}

#[tauri::command]
pub async fn recording_steps(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    recording_id: String,
) -> Result<Vec<RecordingStep>, String> {
    let dir = data_dir(&app)?;
    refuse_while_recording_or_job_runs(&state, &dir, &recording_id)?;
    steps_in(&dir, &recording_id)
}

#[tauri::command]
pub async fn recording_screenshot(
    app: tauri::AppHandle,
    recording_id: String,
    step: u32,
) -> Result<Vec<u8>, String> {
    screenshot_in(&data_dir(&app)?, &recording_id, step)
}

#[tauri::command]
pub async fn recording_unrecorded(
    app: tauri::AppHandle,
    recording_id: String,
) -> Result<Vec<Visit>, String> {
    unrecorded_in(&data_dir(&app)?, &recording_id)
}

#[tauri::command]
pub async fn recording_boxes(
    app: tauri::AppHandle,
    recording_id: String,
) -> Result<LoadedRedactions, String> {
    boxes_in(&data_dir(&app)?, &recording_id)
}

/// Replace one step's boxes; returns what is now stored for it.
#[tauri::command]
pub async fn save_recording_boxes(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    recording_id: String,
    step: u32,
    boxes: Vec<PixelBox>,
) -> Result<Vec<PixelBox>, String> {
    let dir = data_dir(&app)?;
    refuse_while_recording_or_job_runs(&state, &dir, &recording_id)?;
    save_boxes_in(&dir, &recording_id, step, boxes)
}

#[tauri::command]
pub async fn reset_recording_boxes(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    recording_id: String,
) -> Result<(), String> {
    let dir = data_dir(&app)?;
    refuse_while_recording_or_job_runs(&state, &dir, &recording_id)?;
    reset_boxes_in(&dir, &recording_id)
}

#[tauri::command]
pub async fn delete_recording_step(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    recording_id: String,
    step: u32,
) -> Result<(), String> {
    let dir = data_dir(&app)?;
    refuse_while_recording_or_job_runs(&state, &dir, &recording_id)?;
    delete_step_in(&dir, &recording_id, step)
}

/// Refused while that recording is still being recorded or stopped: the
/// session names it until its Stop has finished (`stop.rs` clears it). The
/// ids are compared as UUIDs, the way `store::path` names the file. Also
/// refused while its job runs (`job_runs`).
fn refuse_while_recording_or_job_runs(
    state: &AppState,
    data_dir: &Path,
    recording_id: &str,
) -> Result<(), String> {
    if being_recorded(state, recording_id) {
        return Err(STILL_RECORDING.into());
    }
    refuse_while_job_runs(data_dir, recording_id)
}

/// The session names that recording and it is recorded or stopped.
pub(crate) fn being_recorded(state: &AppState, recording_id: &str) -> bool {
    let wanted = uuid::Uuid::parse_str(recording_id).ok();
    let active = state
        .current_session
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|s| s.recording_id.as_deref())
        .is_some_and(|id| wanted.is_some() && uuid::Uuid::parse_str(id).ok() == wanted);
    let busy = matches!(
        *state
            .recording_status
            .lock()
            .unwrap_or_else(|e| e.into_inner()),
        RecordingStatus::Recording | RecordingStatus::Processing
    );
    active && busy
}

/// The main window says which recording file its review screen shows:
/// `Some` when it opens on one, `None` when it closes.
#[tauri::command]
pub fn set_recording_under_review(state: State<'_, AppState>, recording_id: Option<String>) {
    set_under_review(&state, recording_id);
}

fn set_under_review(state: &AppState, recording_id: Option<String>) {
    *state.under_review.lock().unwrap_or_else(|e| e.into_inner()) = recording_id;
}

/// The review screen shows that recording.
pub(crate) fn under_review(state: &AppState, recording_id: &str) -> bool {
    let held = state.under_review.lock().unwrap_or_else(|e| e.into_inner());
    names(held.as_deref(), recording_id)
}

/// `held` names `recording_id`, compared as UUIDs.
fn names(held: Option<&str>, recording_id: &str) -> bool {
    let wanted = uuid::Uuid::parse_str(recording_id).ok();
    held.is_some_and(|id| wanted.is_some() && uuid::Uuid::parse_str(id).ok() == wanted)
}

/// Retention's deletion fails safe (ADR-0007 point 3): the recording goes only
/// when its job is read and does not run. A file whose job cannot be read (a
/// lock, an I/O error) stays for the next sweep, unless it is `corrupt`, which
/// has no job left to read.
pub(crate) fn delete_unless_job_may_run(
    data_dir: &Path,
    recording_id: &str,
    corrupt: bool,
) -> Result<(), String> {
    match job_runs_in(data_dir, recording_id) {
        Some(false) => {}
        None if corrupt => {}
        Some(true) => return Err(JOB_RUNS.into()),
        None => return Err("retention: job cannot be read".into()),
    }
    delete_recording_in(data_dir, recording_id)
}

/// Refused while it is recorded, while its job runs, and while it is under
/// review and being sent (`generating`: Generate runs; after the hand-off
/// its job runs). The recording under review is deleted too: its edits are
/// on disk, so the review screen loses nothing; the hold is released.
fn delete_checked(
    state: &AppState,
    data_dir: &Path,
    recording_id: &str,
    generating: bool,
) -> Result<(), String> {
    refuse_while_recording_or_job_runs(state, data_dir, recording_id)?;
    // Checked, deleted and released under one lock: a switch to another
    // recording meanwhile keeps its hold, and a failed deletion keeps this one.
    let mut held = state.under_review.lock().unwrap_or_else(|e| e.into_inner());
    let is_held = names(held.as_deref(), recording_id);
    if is_held && generating {
        return Err(SENDING.into());
    }
    delete_recording_in(data_dir, recording_id)?;
    if is_held {
        *held = None;
    }
    drop(held);
    log::info!("review: recording {recording_id} deleted");
    Ok(())
}

/// Deletes the recording; `recordings:deleted` tells the main window, whose
/// review screen returns to the start screen if it showed it.
#[tauri::command]
pub async fn delete_recording(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    recording_id: String,
) -> Result<(), String> {
    use tauri::Emitter;
    let generating = crate::commands::generate::generating();
    delete_checked(&state, &data_dir(&app)?, &recording_id, generating)?;
    let _ = app.emit(
        "recordings:deleted",
        serde_json::json!({ "id": recording_id }),
    );
    Ok(())
}

#[cfg(test)]
mod tests;
