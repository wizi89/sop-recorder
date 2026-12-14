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
        markdown: GUIDE.into(),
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

/// A guide as the server sends it: its title in the front matter.
const GUIDE: &str = "---\ntitle: Rechnung buchen\n---\n# Rechnung buchen";
const FOLDER: &str = "2026-12-13 10-00 Rechnung buchen";

/// The recording's title in its file.
fn title(rec: &FileRecording) -> String {
    let conn = store::open(&rec.data_dir, &rec.id).unwrap();
    read::recording(&conn).unwrap().unwrap().title
}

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
    assert_eq!(fs::read_to_string(folder.join("guide.md")).unwrap(), GUIDE);
    assert!(folder.join("guide.pdf").exists());
    let (job, generated, guide_folder) = stored(&rec);
    assert_eq!((job.state, generated), (JobState::Completed, true));
    assert_eq!(
        guide_folder.as_deref().map(Path::new),
        Some(folder.as_path())
    );
    let notice = notice.expect("a notice");
    assert_eq!(notice.title, "Anleitung fertig: Rechnung buchen");
    assert_eq!(title(&rec), "Rechnung buchen");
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
    second.markdown = "---\ntitle: Rechnung buchen\n---\n# Neu".into();
    second.pdf_url = None;

    finish_job(&rec, "job-2", Ok(second), WEB, no_pdf).await;

    let folder = rec.output_dir.join(FOLDER);
    assert!(fs::read_to_string(folder.join("guide.md"))
        .unwrap()
        .ends_with("# Neu"));
    assert!(!folder.join("guide.pdf").exists());
    assert_eq!(fs::read_dir(&rec.output_dir).unwrap().count(), 1);
}

#[tokio::test]
async fn generating_again_with_a_new_title_renames_the_guide_folder() {
    let (_tmp, rec) = handed_off();
    finish_job(&rec, "job-1", Ok(completed()), WEB, pdf_saved).await;
    record_job(&rec, "job-2");
    let mut second = completed();
    second.markdown = "---\ntitle: Gutschrift buchen\n---\n# Neu".into();
    second.pdf_url = None;

    let notice = finish_job(&rec, "job-2", Ok(second), WEB, no_pdf).await;

    let folder = rec.output_dir.join("2026-12-13 10-00 Gutschrift buchen");
    assert!(folder.join("guide.md").exists());
    assert!(!rec.output_dir.join(FOLDER).exists());
    let (_, _, guide_folder) = stored(&rec);
    assert_eq!(
        guide_folder.as_deref().map(Path::new),
        Some(folder.as_path())
    );
    assert_eq!(title(&rec), "Gutschrift buchen");
    assert_eq!(
        notice.expect("a notice").title,
        "Anleitung fertig: Gutschrift buchen"
    );
}

#[tokio::test]
async fn a_guide_without_a_title_keeps_the_recordings_name() {
    let (_tmp, rec) = handed_off();
    let mut result = completed();
    result.markdown = "# Rechnung buchen".into();

    let notice = finish_job(&rec, "job-1", Ok(result), WEB, pdf_saved).await;

    assert!(rec
        .output_dir
        .join("2026-12-13 10-00 Neue Aufnahme")
        .join("guide.md")
        .exists());
    assert_eq!(title(&rec), "Neue Aufnahme");
    assert_eq!(
        notice.expect("a notice").title,
        "Anleitung fertig: Neue Aufnahme"
    );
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
    assert_eq!(notice.title, "Anleitung fehlgeschlagen: Neue Aufnahme");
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

/// A 10x10 grey PNG.
fn png() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(10, 10, image::Rgba([200, 210, 220, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// Write `msgs` to the recording file.
fn send(rec: &FileRecording, msgs: Vec<Msg>) {
    let writer = store::Writer::spawn(store::open(&rec.data_dir, &rec.id).unwrap()).unwrap();
    for msg in msgs {
        writer.write(msg).unwrap();
    }
}

/// Step `n` with `screenshot` and a box over its top-left 4x4 pixels.
fn boxed_step(n: u32, screenshot: Vec<u8>) -> Vec<Msg> {
    let meta = crate::output::step_meta::StepMeta {
        order: n,
        timestamp_seconds: n as f64,
        click_x: Some(1),
        click_y: Some(1),
        trigger: "click".into(),
        marker_box: None,
        capture_scope: crate::output::step_meta::CaptureScope::Window,
        password_check: crate::output::step_meta::PasswordCheck::Ok,
        window_list_partial: false,
    };
    vec![
        Msg::Step(store::Step { meta, screenshot }),
        Msg::Boxes {
            step: n,
            boxes: vec![[0, 0, 4, 4]],
        },
    ]
}

/// A guide for steps 1 to 3 whose image links point at the server's files.
fn with_images() -> sse::SSEResultPayload {
    let mut result = completed();
    result.markdown =
        "---\ntitle: Rechnung buchen\n---\n# Rechnung buchen\n\n![Schritt 1](images/step_01.png)\n\
        ![Schritt 2](https://cdn.example/g-1/step_02.png)\n![Schritt 3](step_03.png)\n"
            .into();
    result.pdf_url = None;
    result
}

/// The files in the guide folder's `bilder/`, sorted.
fn bilder(rec: &FileRecording) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(rec.output_dir.join(FOLDER).join("bilder"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The pixel at (x, y) of `bilder/<name>`.
fn pixel(rec: &FileRecording, name: &str, x: u32, y: u32) -> [u8; 4] {
    let path = rec.output_dir.join(FOLDER).join("bilder").join(name);
    image::open(path).unwrap().to_rgba8().get_pixel(x, y).0
}

#[tokio::test]
async fn a_completed_job_writes_the_redacted_images_and_links_the_guide_to_them() {
    let (_tmp, rec) = handed_off();
    send(&rec, (1..=3).flat_map(|n| boxed_step(n, png())).collect());

    finish_job(&rec, "job-1", Ok(with_images()), WEB, no_pdf).await;

    assert_eq!(bilder(&rec), ["step_01.png", "step_02.png", "step_03.png"]);
    for name in bilder(&rec) {
        assert_eq!(pixel(&rec, &name, 0, 0), [0, 0, 0, 255], "{name} boxed");
        assert_eq!(pixel(&rec, &name, 3, 3), [0, 0, 0, 255], "{name} boxed");
        assert_eq!(pixel(&rec, &name, 5, 5), [200, 210, 220, 255], "{name}");
    }
    let folder = rec.output_dir.join(FOLDER);
    let guide = fs::read_to_string(folder.join("guide.md")).unwrap();
    assert_eq!(
        guide,
        "---\ntitle: Rechnung buchen\n---\n# Rechnung buchen\n\n![Schritt 1](bilder/step_01.png)\n\
        ![Schritt 2](bilder/step_02.png)\n![Schritt 3](bilder/step_03.png)\n"
    );
}

#[tokio::test]
async fn generating_again_replaces_the_images() {
    let (_tmp, rec) = handed_off();
    send(&rec, (1..=3).flat_map(|n| boxed_step(n, png())).collect());
    finish_job(&rec, "job-1", Ok(with_images()), WEB, no_pdf).await;
    send(&rec, vec![Msg::DeleteStep(2)]);
    record_job(&rec, "job-2");
    let mut second = with_images();
    second.job_id = Some("job-2".into());

    finish_job(&rec, "job-2", Ok(second), WEB, no_pdf).await;

    assert_eq!(bilder(&rec), ["step_01.png", "step_03.png"]);
}

#[tokio::test]
async fn a_step_whose_box_cannot_be_applied_has_no_image() {
    let (_tmp, rec) = handed_off();
    let mut msgs = boxed_step(1, png());
    msgs.extend(boxed_step(2, b"not a png".to_vec()));
    send(&rec, msgs);

    let notice = finish_job(&rec, "job-1", Ok(with_images()), WEB, no_pdf).await;

    assert!(notice.is_some());
    assert_eq!(bilder(&rec), ["step_01.png"]);
    assert!(rec.output_dir.join(FOLDER).join("guide.md").exists());
    let (job, _, _) = stored(&rec);
    assert_eq!(job.state, JobState::Completed);
}

const WEEK: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 3600);

#[test]
fn the_listing_names_a_recording_whose_job_runs() {
    let (_tmp, rec) = handed_off();

    let listed = list_jobs(&rec.data_dir, std::time::SystemTime::now());

    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].0.as_str(), listed[0].1.as_str()),
        (fixture::ID, "job-1")
    );
}

#[tokio::test]
async fn the_listing_skips_ended_old_unnamed_and_too_new_files() {
    let (_tmp, rec) = handed_off();
    let later = std::time::SystemTime::now() + WEEK + WEEK;
    assert!(list_jobs(&rec.data_dir, later).is_empty());

    finish_job(
        &rec,
        "job-1",
        Err(JobError::Failed("x".into())),
        WEB,
        no_pdf,
    )
    .await;
    assert!(list_jobs(&rec.data_dir, std::time::SystemTime::now()).is_empty());

    let dir = rec.data_dir.join(store::DIR);
    fs::write(dir.join("notes.sqlite"), b"").unwrap();
    fs::write(dir.join("readme.txt"), b"").unwrap();
    let newer = "1b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    let conn = store::open(&rec.data_dir, newer).unwrap();
    conn.pragma_update(None, "user_version", 99).unwrap();
    drop(conn);
    let none = "2b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";
    drop(store::open(&rec.data_dir, none).unwrap());

    assert!(list_jobs(&rec.data_dir, std::time::SystemTime::now()).is_empty());
    // No data folder at all is no error either.
    assert!(list_jobs(&rec.output_dir, std::time::SystemTime::now()).is_empty());
}

#[tokio::test]
async fn the_listing_names_a_generated_recording_sent_again() {
    let (_tmp, rec) = handed_off();
    finish_job(&rec, "job-1", Ok(completed()), WEB, pdf_saved).await;
    assert!(list_jobs(&rec.data_dir, std::time::SystemTime::now()).is_empty());

    record_job(&rec, "job-2");

    let listed = list_jobs(&rec.data_dir, std::time::SystemTime::now());
    assert_eq!(listed, vec![(fixture::ID.to_string(), "job-2".to_string())]);
}
