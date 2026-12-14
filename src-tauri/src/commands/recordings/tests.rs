use std::path::Path;

use super::*;
use crate::output::job::JobState;
use crate::output::step_meta::{CaptureScope, PasswordCheck, StepMeta};
use crate::store::{self, Job, Msg, Recording, RecordingState, Step, Writer};

const OLD: &str = "11111111-1111-4111-8111-111111111111";
const NEW: &str = "22222222-2222-4222-8222-222222222222";

/// A started recording `id` whose Start is `started_at`.
fn started(data: &Path, id: &str, started_at: &str) -> Writer {
    let writer = Writer::spawn(store::open(data, id).unwrap()).unwrap();
    writer
        .write(Msg::Start(Recording {
            id: id.to_string(),
            title: format!("Aufnahme {id}"),
            started_at: started_at.to_string(),
            stopped_at: None,
            capture_settings: "{}".to_string(),
            state: RecordingState::Recording,
            generated: false,
            guide_folder: None,
            upload_key: None,
        }))
        .unwrap();
    writer
}

fn step(number: u32, seconds: f64) -> Msg {
    Msg::Step(Step {
        meta: StepMeta {
            order: number,
            timestamp_seconds: seconds,
            click_x: None,
            click_y: None,
            trigger: "click".to_string(),
            marker_box: None,
            capture_scope: CaptureScope::Window,
            password_check: PasswordCheck::Ok,
            window_list_partial: false,
        },
        screenshot: vec![1; 32],
    })
}

fn job(state: JobState) -> Msg {
    job_at(state, chrono::Utc::now())
}

/// Job-1 in `state`, handed off at `created_at`.
fn job_at(state: JobState, created_at: chrono::DateTime<chrono::Utc>) -> Msg {
    Msg::Job(Job {
        job_id: "job-1".to_string(),
        created_at: created_at.to_rfc3339(),
        state,
        server_text: None,
        ended: false,
    })
}

fn ended(state: JobState, server_text: Option<&str>, generated: bool) -> Msg {
    Msg::JobEnded {
        job_id: "job-1".to_string(),
        state,
        server_text: server_text.map(str::to_string),
        generated,
    }
}

fn only(data: &Path) -> RecordingEntry {
    let mut list = list_in(data).unwrap();
    assert_eq!(list.recordings.len(), 1);
    list.recordings.remove(0)
}

#[test]
fn list_recordings_returns_every_file_newest_first_with_count_and_size() {
    let data = tempfile::tempdir().unwrap();
    let old = started(data.path(), OLD, "2026-12-13T10:00:00+01:00");
    old.write(step(1, 2.0)).unwrap();
    old.write(step(2, 75.5)).unwrap();
    old.write(Msg::Stop {
        stopped_at: "2026-12-13T10:05:00+01:00".to_string(),
    })
    .unwrap();
    drop(old);
    // Later, though its local time reads earlier: ordered by the instant.
    drop(started(data.path(), NEW, "2026-12-13T09:30:00Z"));

    let list = list_in(data.path()).unwrap();

    let ids: Vec<_> = list.recordings.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, [NEW, OLD]);
    assert_eq!(list.count, 2);
    let old = &list.recordings[1];
    assert_eq!(
        old.title.as_deref(),
        Some(format!("Aufnahme {OLD}").as_str())
    );
    assert_eq!(old.started_at.as_deref(), Some("2026-12-13T10:00:00+01:00"));
    assert_eq!(old.stopped_at.as_deref(), Some("2026-12-13T10:05:00+01:00"));
    assert_eq!(
        old.last_step_at.as_deref(),
        Some("2026-12-13T10:01:15.500+01:00")
    );
    assert_eq!(old.step_count, 2);
    let file = store::path(data.path(), OLD).unwrap();
    assert_eq!(old.bytes, std::fs::metadata(&file).unwrap().len());
    let new = &list.recordings[0];
    assert_eq!(new.step_count, 0);
    assert_eq!(new.stopped_at, None);
    assert_eq!(new.last_step_at, None);
    assert_eq!(list.total_bytes, old.bytes + new.bytes);
    assert!(list.total_bytes > 0);
}

#[test]
fn list_recordings_counts_a_leftover_journal_in_the_size() {
    let data = tempfile::tempdir().unwrap();
    drop(started(data.path(), OLD, "2026-12-13T10:00:00+01:00"));
    let file = store::path(data.path(), OLD).unwrap();
    let mut journal = file.clone().into_os_string();
    journal.push("-journal");
    std::fs::write(&journal, [0u8; 100]).unwrap();
    let entry = only(data.path());
    assert_eq!(entry.bytes, std::fs::metadata(&file).unwrap().len() + 100);
}

#[test]
fn list_recordings_state_not_sent_without_a_job() {
    let data = tempfile::tempdir().unwrap();
    drop(started(data.path(), OLD, "2026-12-13T10:00:00+01:00"));
    let entry = only(data.path());
    assert_eq!(entry.state, ListState::NotSent);
    assert_eq!(entry.job_state, None);
    assert!(!entry.generated && !entry.too_new && !entry.broken);
}

#[test]
fn list_recordings_state_processing_while_the_job_is_queued_or_processing() {
    for state in [JobState::Queued, JobState::Processing] {
        let data = tempfile::tempdir().unwrap();
        let writer = started(data.path(), OLD, "2026-12-13T10:00:00+01:00");
        writer.write(job(state)).unwrap();
        drop(writer);
        let entry = only(data.path());
        assert_eq!(entry.state, ListState::Processing, "{state:?}");
        assert_eq!(entry.job_state, Some(state));
    }
}

#[test]
fn list_recordings_state_failed_with_the_server_text() {
    let data = tempfile::tempdir().unwrap();
    let writer = started(data.path(), OLD, "2026-12-13T10:00:00+01:00");
    writer.write(job(JobState::Queued)).unwrap();
    writer
        .write(ended(JobState::Failed, Some("too many steps"), false))
        .unwrap();
    drop(writer);
    let entry = only(data.path());
    assert_eq!(entry.state, ListState::Failed);
    assert_eq!(entry.server_text.as_deref(), Some("too many steps"));
}

#[test]
fn list_recordings_state_done_once_generated() {
    let data = tempfile::tempdir().unwrap();
    let writer = started(data.path(), OLD, "2026-12-13T10:00:00+01:00");
    writer.write(job(JobState::Queued)).unwrap();
    writer
        .write(ended(JobState::Completed, None, true))
        .unwrap();
    drop(writer);
    let entry = only(data.path());
    assert_eq!(entry.state, ListState::Done);
    assert!(entry.generated);
}

#[test]
fn list_recordings_state_failed_for_a_generated_recording_whose_later_job_failed() {
    let data = tempfile::tempdir().unwrap();
    let writer = started(data.path(), OLD, "2026-12-13T10:00:00+01:00");
    writer.write(job(JobState::Queued)).unwrap();
    writer
        .write(ended(JobState::Completed, None, true))
        .unwrap();
    writer.write(job(JobState::Queued)).unwrap();
    writer
        .write(ended(JobState::Failed, Some("server down"), false))
        .unwrap();
    drop(writer);
    let entry = only(data.path());
    assert_eq!(entry.state, ListState::Failed);
    assert!(entry.generated);
}

#[test]
fn list_recordings_state_processing_for_a_generated_recording_sent_again() {
    let data = tempfile::tempdir().unwrap();
    let writer = started(data.path(), OLD, "2026-12-13T10:00:00+01:00");
    writer.write(job(JobState::Queued)).unwrap();
    writer
        .write(ended(JobState::Completed, None, true))
        .unwrap();
    writer.write(job(JobState::Processing)).unwrap();
    drop(writer);
    assert_eq!(only(data.path()).state, ListState::Processing);
}

#[test]
fn list_recordings_state_not_processing_for_a_job_handed_off_over_a_week_ago() {
    let data = tempfile::tempdir().unwrap();
    let writer = started(data.path(), OLD, "2026-12-13T10:00:00+01:00");
    let old = chrono::Utc::now() - chrono::Duration::days(8);
    writer.write(job_at(JobState::Processing, old)).unwrap();
    drop(writer);
    assert_eq!(only(data.path()).state, ListState::NotSent);
}

#[test]
fn list_recordings_state_done_for_a_guide_generated_but_not_saved() {
    let data = tempfile::tempdir().unwrap();
    let writer = started(data.path(), OLD, "2026-12-13T10:00:00+01:00");
    writer.write(job(JobState::Processing)).unwrap();
    writer
        .write(ended(JobState::Processing, None, true))
        .unwrap();
    drop(writer);
    assert_eq!(only(data.path()).state, ListState::Done);
}

#[test]
fn list_recordings_flags_a_file_from_a_newer_app_and_leaves_it_untouched() {
    let data = tempfile::tempdir().unwrap();
    drop(started(data.path(), OLD, "2026-12-13T10:00:00+01:00"));
    let conn = store::open(data.path(), OLD).unwrap();
    conn.pragma_update(None, "user_version", 99).unwrap();
    drop(conn);
    let file = store::path(data.path(), OLD).unwrap();
    let before = std::fs::read(&file).unwrap();

    let entry = only(data.path());

    assert!(entry.too_new);
    assert_eq!(entry.id, OLD);
    assert_eq!(entry.title, None);
    assert_eq!(entry.bytes, before.len() as u64);
    assert_eq!(std::fs::read(&file).unwrap(), before);
    let conn = rusqlite::Connection::open(&file).unwrap();
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, 99);
    drop(conn);
    // Opening it stays refused.
    let err = crate::commands::review_file::open_existing(data.path(), OLD).unwrap_err();
    assert_eq!(err, store::Error::TooNew.to_string());
}

#[test]
fn list_recordings_shows_a_broken_file_with_only_its_id_and_size() {
    let data = tempfile::tempdir().unwrap();
    drop(started(data.path(), OLD, "2026-12-13T10:00:00+01:00"));
    let dir = data.path().join(store::DIR);
    std::fs::create_dir_all(&dir).unwrap();
    let file = store::path(data.path(), NEW).unwrap();
    std::fs::write(&file, vec![7u8; 4096]).unwrap();
    let mut journal = file.clone().into_os_string();
    journal.push("-journal");
    std::fs::write(&journal, [0u8; 100]).unwrap();

    let list = list_in(data.path()).unwrap();

    let ids: Vec<_> = list.recordings.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(
        ids,
        [OLD, NEW],
        "a broken file has no Start, so it sorts last"
    );
    assert_eq!(list.count, 2);
    let broken = &list.recordings[1];
    assert!(broken.broken && !broken.too_new);
    assert_eq!(broken.bytes, 4096 + 100);
    assert_eq!(broken.title, None);
    assert_eq!(broken.started_at, None);
    assert_eq!(broken.step_count, 0);
    assert!(!list.recordings[0].broken);
    assert_eq!(list.total_bytes, list.recordings[0].bytes + 4196);
    assert_eq!(std::fs::read(&file).unwrap(), vec![7u8; 4096]);
}

#[test]
fn list_recordings_shows_a_file_with_an_unknown_schema_version_as_broken() {
    let data = tempfile::tempdir().unwrap();
    drop(started(data.path(), OLD, "2026-12-13T10:00:00+01:00"));
    let conn = store::open(data.path(), OLD).unwrap();
    conn.pragma_update(None, "user_version", -1).unwrap();
    drop(conn);
    let entry = only(data.path());
    assert!(entry.broken && !entry.too_new);
    assert_eq!(entry.id, OLD);
    assert_eq!(entry.title, None);
}

#[test]
fn list_recordings_guide_folder_only_while_it_is_a_directory() {
    let data = tempfile::tempdir().unwrap();
    let guide = data.path().join("guide");
    std::fs::create_dir(&guide).unwrap();
    let writer = started(data.path(), OLD, "2026-12-13T10:00:00+01:00");
    writer
        .write(Msg::GuideFolder(guide.to_string_lossy().into_owned()))
        .unwrap();
    drop(writer);
    assert_eq!(only(data.path()).guide_folder, Some(guide.clone()));
    std::fs::remove_dir(&guide).unwrap();
    assert_eq!(only(data.path()).guide_folder, None);
    std::fs::write(&guide, b"not a folder").unwrap();
    assert_eq!(only(data.path()).guide_folder, None);
}

#[test]
fn list_recordings_skips_names_that_are_not_a_uuid_and_files_without_a_recording_row() {
    let data = tempfile::tempdir().unwrap();
    drop(started(data.path(), OLD, "2026-12-13T10:00:00+01:00"));
    // Opened, so it has a schema, but Start never wrote its row.
    drop(store::open(data.path(), NEW).unwrap());
    let dir = data.path().join(store::DIR);
    std::fs::write(dir.join("notes.sqlite"), b"x").unwrap();
    std::fs::write(dir.join(format!("{OLD}.txt")), b"x").unwrap();
    std::fs::create_dir(dir.join("33333333-3333-4333-8333-333333333333.sqlite")).unwrap();

    let list = list_in(data.path()).unwrap();

    let ids: Vec<_> = list.recordings.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, [OLD]);
    assert_eq!(list.count, 1);
    assert!(!dir.join("notes.sqlite-journal").exists());
}

#[test]
fn list_recordings_is_empty_without_a_recordings_folder() {
    let data = tempfile::tempdir().unwrap();
    let list = list_in(data.path()).unwrap();
    assert!(list.recordings.is_empty());
    assert_eq!((list.count, list.total_bytes), (0, 0));
    assert!(!data.path().join(store::DIR).exists());
}

#[test]
fn list_recordings_shows_a_step_time_out_of_range_without_a_last_step_time() {
    for seconds in [1e18, f64::NEG_INFINITY] {
        let data = tempfile::tempdir().unwrap();
        let writer = started(data.path(), OLD, "2026-12-13T10:00:00+01:00");
        writer.write(step(1, seconds)).unwrap();
        drop(writer);
        let entry = only(data.path());
        assert_eq!(entry.step_count, 1);
        assert_eq!(entry.last_step_at, None);
    }
}
