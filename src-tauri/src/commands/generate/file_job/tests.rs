use super::*;
use crate::output::job::JobState;
use crate::store::{self, fixture, read};
use std::fs;
use std::path::Path;
use tempfile::{tempdir, TempDir};

const WEB: &str = "https://app.example";

/// A stopped recording file handed off as job-1, and its output folder.
fn handed_off() -> (TempDir, FileRecording) {
    let tmp = tempdir().unwrap();
    drop(fixture::started(&tmp.path().join("data")));
    let rec = FileRecording {
        data_dir: tmp.path().join("data"),
        id: fixture::ID.to_string(),
        output_dir: tmp.path().join("Anleitungen"),
    };
    record_job(&rec, "job-1");
    (tmp, rec)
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

/// The file's job and its `generated` and `guide_folder`.
fn stored(rec: &FileRecording) -> (store::Job, bool, Option<String>) {
    let conn = store::open(&rec.data_dir, &rec.id).unwrap();
    let r = read::recording(&conn).unwrap().unwrap();
    (
        read::job(&conn).unwrap().unwrap(),
        r.generated,
        r.guide_folder,
    )
}

async fn pdf_saved(url: String, folder: PathBuf) -> Result<export::PdfOutcome, String> {
    assert_eq!(url, "/guides/g-1/export/guide.pdf");
    fs::write(folder.join("guide.pdf"), b"%PDF").unwrap();
    Ok(export::PdfOutcome::Saved)
}

async fn no_pdf(_: String, _: PathBuf) -> Result<export::PdfOutcome, String> {
    panic!("no PDF is fetched here")
}

const FOLDER: &str = "2026-12-13 10-00 SOP 2026-12-13 10-00-00";

#[test]
fn the_hand_off_is_recorded_in_the_file() {
    let (_tmp, rec) = handed_off();

    let (job, generated, _) = stored(&rec);
    assert_eq!(
        (job.job_id.as_str(), job.state, job.server_text, generated),
        ("job-1", JobState::Processing, None, false)
    );
    assert!(chrono::DateTime::parse_from_rfc3339(&job.created_at).is_ok());
}

/// One send keeps its key until its job ends; a re-send after a send that got
/// no job id gets the same key, a send after a failed job a new one.
#[tokio::test]
async fn the_upload_key_is_stored_before_the_send_and_kept_until_its_job_ends() {
    let tmp = tempdir().unwrap();
    drop(fixture::started(&tmp.path().join("data")));
    let rec = FileRecording {
        data_dir: tmp.path().join("data"),
        id: fixture::ID.to_string(),
        output_dir: tmp.path().join("Anleitungen"),
    };
    let on_disk = || {
        let conn = store::open(&rec.data_dir, &rec.id).unwrap();
        read::recording(&conn).unwrap().unwrap().upload_key
    };

    let first = upload_key(&rec).unwrap();
    assert_eq!(on_disk().as_deref(), Some(first.as_str()));
    assert!(uuid::Uuid::parse_str(&first).is_ok(), "{first}");
    // The send got no job id: the unfinished recording sends again.
    assert_eq!(upload_key(&rec).unwrap(), first);

    record_job(&rec, "job-1");
    let failed = Err(JobError::Failed("Kein Ton".into()));
    finish_job(&rec, "job-1", failed, WEB, no_pdf).await;

    let second = upload_key(&rec).unwrap();
    assert_ne!(second, first);
    assert_eq!(on_disk(), Some(second));
}

/// A stored key that is no UUID would fail every send as a header value.
#[test]
fn a_damaged_upload_key_is_replaced() {
    let tmp = tempdir().unwrap();
    drop(fixture::started(&tmp.path().join("data")));
    let rec = FileRecording {
        data_dir: tmp.path().join("data"),
        id: fixture::ID.to_string(),
        output_dir: tmp.path().join("Anleitungen"),
    };
    write(&rec, Msg::UploadKey("bad\r\nX-Evil: 1".into())).unwrap();

    let key = upload_key(&rec).unwrap();

    assert!(uuid::Uuid::parse_str(&key).is_ok(), "{key}");
}

#[tokio::test]
async fn a_completed_job_saves_the_guide_into_its_guide_folder() {
    let (_tmp, rec) = handed_off();

    let notice = finish_job(&rec, "job-1", Ok(completed()), WEB, pdf_saved).await;

    let folder = rec.output_dir.join(FOLDER);
    assert_eq!(
        fs::read_to_string(folder.join("guide.md")).unwrap(),
        "# Rechnung buchen"
    );
    assert!(folder.join("guide.pdf").exists());
    let (job, generated, guide_folder) = stored(&rec);
    assert_eq!((job.state, generated), (JobState::Completed, true));
    assert_eq!(
        guide_folder.as_deref().map(Path::new),
        Some(folder.as_path())
    );
    let notice = notice.expect("a notice");
    assert_eq!(notice.title, "Anleitung fertig: SOP 2026-12-13 10-00-00");
    assert_eq!(
        notice.url.as_deref(),
        Some("https://app.example/chat?guideId=g-1")
    );
}

#[tokio::test]
async fn generating_again_writes_into_the_same_guide_folder() {
    let (_tmp, rec) = handed_off();
    finish_job(&rec, "job-1", Ok(completed()), WEB, pdf_saved).await;
    record_job(&rec, "job-2");
    let mut second = completed();
    second.markdown = "# Neu".into();
    second.pdf_url = None;

    finish_job(&rec, "job-2", Ok(second), WEB, no_pdf).await;

    let folder = rec.output_dir.join(FOLDER);
    assert_eq!(
        fs::read_to_string(folder.join("guide.md")).unwrap(),
        "# Neu"
    );
    assert!(!folder.join("guide.pdf").exists());
    assert_eq!(fs::read_dir(&rec.output_dir).unwrap().count(), 1);
}

#[tokio::test]
async fn a_completed_job_whose_guide_was_not_saved_still_counts_as_generated() {
    let (_tmp, rec) = handed_off();
    // A file where the output folder goes: no guide folder can be made.
    fs::write(&rec.output_dir, b"").unwrap();

    let notice = finish_job(&rec, "job-1", Ok(completed()), WEB, no_pdf).await;

    assert_eq!(notice, None);
    let (job, generated, guide_folder) = stored(&rec);
    assert_eq!(
        (job.state, generated, guide_folder),
        (JobState::Processing, true, None)
    );
}

#[tokio::test]
async fn a_failed_job_keeps_the_servers_text() {
    let (_tmp, rec) = handed_off();
    let text = "Personenbezogene Daten erkannt. Erzeugung abgebrochen.";

    let notice = finish_job(
        &rec,
        "job-1",
        Err(JobError::Failed(text.into())),
        WEB,
        no_pdf,
    )
    .await;

    let (job, generated, _) = stored(&rec);
    assert_eq!(
        (job.state, job.server_text.as_deref(), generated),
        (JobState::Failed, Some(text), false)
    );
    let notice = notice.expect("a notice");
    assert_eq!(
        notice.title,
        "Anleitung fehlgeschlagen: SOP 2026-12-13 10-00-00"
    );
    assert_eq!(notice.body.as_deref(), Some(text));
}

#[tokio::test]
async fn a_job_that_may_still_run_stays_processing() {
    let (_tmp, rec) = handed_off();

    let notice = finish_job(
        &rec,
        "job-1",
        Err(JobError::Unfinished("120 poll attempts".into())),
        WEB,
        no_pdf,
    )
    .await;

    assert_eq!(notice, None);
    assert_eq!(stored(&rec).0.state, JobState::Processing);
    assert!(!rec.output_dir.exists());
}

#[tokio::test]
async fn an_older_job_ending_leaves_a_newer_hand_off_alone() {
    let (_tmp, rec) = handed_off();
    record_job(&rec, "job-2");

    let failed = finish_job(
        &rec,
        "job-1",
        Err(JobError::Failed("x".into())),
        WEB,
        no_pdf,
    )
    .await;
    let done = finish_job(&rec, "job-1", Ok(completed()), WEB, no_pdf).await;

    assert_eq!((failed, done), (None, None));
    let (job, generated, _) = stored(&rec);
    assert_eq!(
        (job.job_id.as_str(), job.state, job.server_text, generated),
        ("job-2", JobState::Processing, None, false)
    );
    assert!(!rec.output_dir.exists());
}

#[tokio::test]
async fn a_deleted_recording_file_is_not_made_again() {
    let (_tmp, rec) = handed_off();
    fs::remove_file(store::path(&rec.data_dir, &rec.id).unwrap()).unwrap();

    let notice = finish_job(
        &rec,
        "job-1",
        Err(JobError::Failed("x".into())),
        WEB,
        no_pdf,
    )
    .await;

    assert_eq!(notice, None);
    assert!(!store::path(&rec.data_dir, &rec.id).unwrap().exists());
}
