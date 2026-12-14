//! A recording file's job (ADR-0007 points 2 and 3): the hand-off, and how
//! the job ended, are recorded in the file; a completed job's guide goes into
//! the recording's guide folder in the output folder.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::commands::review_file::{job_runs, open_existing};
use crate::network::jobs::{self, JobError};
use crate::network::{export, sse};
use crate::output::{guide_folder, job, markdown};
use crate::store::{self, read, Msg, Writer};

use super::{bilder, handoff, notify, save};

/// A recording file `id` in `data_dir`, whose guide goes into `output_dir`.
#[derive(Clone)]
pub(super) struct FileRecording {
    pub data_dir: PathBuf,
    pub id: String,
    pub output_dir: PathBuf,
}

/// The upload key for a send of the recording: the stored one while its
/// send's job has not ended (that send got no job id, or a re-send of it), or a
/// new one, written to the file before it is returned, so it is on disk
/// before the first request goes out.
pub(super) fn upload_key(rec: &FileRecording) -> Result<String, String> {
    let (recording, _) = current(rec)?;
    // A key that is no UUID (a damaged file) would fail every send as a
    // header; a new one is safe.
    if let Some(key) = recording
        .upload_key
        .filter(|k| uuid::Uuid::parse_str(k).is_ok())
    {
        return Ok(key);
    }
    let key = uuid::Uuid::new_v4().to_string();
    write(rec, Msg::UploadKey(key.clone()))?;
    Ok(key)
}

/// Record the job, `processing`, before the app is told it can go on.
pub(super) fn record_job(rec: &FileRecording, job_id: &str) {
    let job = store::Job {
        job_id: job_id.to_string(),
        created_at: chrono::Utc::now().to_rfc3339(),
        state: job::JobState::Processing,
        server_text: None,
        ended: false,
    };
    // The server has the job either way; following it is still worth it.
    if let Err(e) = write(rec, Msg::Job(job)) {
        log::error!(
            "generate: job {job_id} not recorded in recording {}: {e}",
            rec.id
        );
    }
    log::info!("generate: handed off as job {job_id}");
}

/// One message to the recording file, through a writer of its own.
fn write(rec: &FileRecording, msg: Msg) -> Result<(), String> {
    let conn = open_existing(&rec.data_dir, &rec.id)?;
    let writer = Writer::spawn(conn).map_err(|e| e.to_string())?;
    writer.write(msg).map_err(|e| e.to_string())
}

/// Record the job in the file and follow it in the background.
pub(super) fn hand_off(
    rec: FileRecording,
    job_id: String,
    token: String,
    api_url: Option<String>,
    api_base: &'static str,
    web_base: &'static str,
) {
    record_job(&rec, &job_id);
    follow(
        rec,
        job_id,
        token,
        api_url,
        api_base,
        web_base,
        handoff::POLL_ATTEMPTS,
    );
}

/// Every recording file in `data_dir` whose job runs (`job_runs`), as its id
/// and job id. A file not named by a UUID, one from a newer app, or one
/// without a job is skipped; a missing folder lists nothing.
pub(super) fn list_jobs(data_dir: &Path, now: SystemTime) -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(data_dir.join(store::DIR)) else {
        return Vec::new();
    };
    entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "sqlite"))
        .filter_map(|p| p.file_stem()?.to_str().map(String::from))
        .filter(|id| uuid::Uuid::parse_str(id).is_ok())
        .filter_map(|id| {
            let conn = open_existing(data_dir, &id)
                .inspect_err(|e| log::warn!("catch-up: recording {id} skipped: {e}"))
                .ok()?;
            let job = read::job(&conn).ok()??;
            job_runs(Some(&job), now).then_some((id, job.job_id))
        })
        .collect()
}

/// Poll the file's job for up to `attempts` in the background, save what it
/// ended in (`finish_job`) and notify the user.
pub(super) fn follow(
    rec: FileRecording,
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
        let fetch_pdf = |pdf_url: String, folder: PathBuf| async move {
            export::download_pdf(&token, &pdf_url, api_url.as_deref(), api_base, &folder).await
        };
        if let Some(notice) = finish_job(&rec, &job_id, outcome, web_base, fetch_pdf).await {
            notify::show(notice);
        }
    });
}

/// Save what a job ended in: `completed` saves the guide into the guide
/// folder; `failed` keeps the server's text. A job no longer the recording's,
/// or one that may still run, is left alone. Gives the notification for a
/// job that ended here. `fetch_pdf` gets the `pdf_url` and the guide folder.
pub(super) async fn finish_job<F, Fut>(
    rec: &FileRecording,
    job_id: &str,
    outcome: Result<sse::SSEResultPayload, JobError>,
    web_base: &str,
    fetch_pdf: F,
) -> Option<notify::Notice>
where
    F: FnOnce(String, PathBuf) -> Fut,
    Fut: Future<Output = Result<export::PdfOutcome, String>>,
{
    let (recording, job) = match current(rec) {
        Ok(found) => found,
        Err(e) => {
            log::error!("generate: job {job_id} ended, recording {}: {e}", rec.id);
            return None;
        }
    };
    if job.as_ref().map(|j| j.job_id.as_str()) != Some(job_id) {
        log::warn!(
            "generate: job {job_id} ended, recording {} was sent again since",
            rec.id
        );
        return None;
    }
    let mut guide_id = None;
    let mut title = recording.title.clone();
    let (state, server_text) = match outcome {
        Ok(result) => match save_guide(rec, &recording, &result, fetch_pdf).await {
            Ok(saved) => {
                guide_id = result.guide_id;
                title = saved;
                (job::JobState::Completed, None)
            }
            Err(e) => {
                // Generated all the same (ADR-0007 point 3); still
                // `processing`, so asking again later can save it.
                log::error!("generate: job {job_id} completed, not saved: {e}");
                (job::JobState::Processing, None)
            }
        },
        Err(JobError::Failed(text)) => {
            log::warn!("generate: job {job_id} failed: {text}");
            (job::JobState::Failed, Some(text))
        }
        Err(JobError::Unfinished(why)) => {
            log::warn!("generate: job {job_id} not finished yet: {why}");
            return None;
        }
    };
    let generated = state != job::JobState::Failed;
    let ended = Msg::JobEnded {
        job_id: job_id.to_string(),
        state,
        server_text: server_text.clone(),
        generated,
    };
    if let Err(e) = write(rec, ended) {
        log::error!("generate: job {job_id} state not saved: {e}");
        return None;
    }
    let ended = job::Job {
        job_id: job_id.to_string(),
        guide_title: title,
        created_at: String::new(),
        state,
        error: server_text,
    };
    notify::notice(&ended, guide_id.as_deref(), web_base)
}

/// The recording's row and its job, read from the file.
fn current(rec: &FileRecording) -> Result<(store::Recording, Option<store::Job>), String> {
    let conn = open_existing(&rec.data_dir, &rec.id)?;
    let text = |e: store::Error| e.to_string();
    let recording = read::recording(&conn)
        .map_err(text)?
        .ok_or("no recording row")?;
    Ok((recording, read::job(&conn).map_err(text)?))
}

/// Save the guide into the recording's guide folder, named from the guide's
/// title (storing a new or renamed one), with the steps' images in `bilder/`
/// and the guide's image links pointing there. The recording takes the
/// guide's title, which is returned; a guide without one keeps the
/// recording's.
async fn save_guide<F, Fut>(
    rec: &FileRecording,
    recording: &store::Recording,
    result: &sse::SSEResultPayload,
    fetch_pdf: F,
) -> Result<String, String>
where
    F: FnOnce(String, PathBuf) -> Fut,
    Fut: Future<Output = Result<export::PdfOutcome, String>>,
{
    let title = markdown::title(&result.markdown).unwrap_or_else(|| recording.title.clone());
    let (folder, changed) = guide_folder::resolve(
        &rec.output_dir,
        recording.guide_folder.as_deref(),
        &recording.started_at,
        &title,
    )
    .map_err(|e| format!("no guide folder in {}: {e}", rec.output_dir.display()))?;
    if changed {
        write(rec, Msg::GuideFolder(folder.to_string_lossy().into_owned()))?;
    }
    bilder::write(
        &open_existing(&rec.data_dir, &rec.id)?,
        &folder.join(bilder::DIR),
    )?;
    let result = sse::SSEResultPayload {
        markdown: bilder::relink(&result.markdown),
        ..result.clone()
    };
    let for_pdf = folder.clone();
    save::save_result(&result, &folder, |pdf_url| fetch_pdf(pdf_url, for_pdf)).await?;
    if title != recording.title {
        write(rec, Msg::Title(title.clone()))?;
    }
    Ok(title)
}

#[cfg(test)]
mod tests;
