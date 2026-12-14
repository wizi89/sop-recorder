use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::*;
use crate::output::job::JobState;
use crate::output::step_meta::{CaptureScope, PasswordCheck, StepMeta};
use crate::store::{self, Job, Msg, Recording, RecordingState, Step, Writer};

const OLD: &str = "11111111-1111-4111-8111-111111111111";
const NEW: &str = "22222222-2222-4222-8222-222222222222";
const START: &str = "2026-11-01T10:00:00+00:00";
const STOP: &str = "2026-11-01T11:00:00+00:00";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn at(rfc3339: &str) -> SystemTime {
    chrono::DateTime::parse_from_rfc3339(rfc3339)
        .unwrap()
        .into()
}

fn idle(_: &str) -> bool {
    false
}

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

fn stopped(data: &Path, id: &str) -> Writer {
    let writer = started(data, id, START);
    writer
        .write(Msg::Stop {
            stopped_at: STOP.to_string(),
        })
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
    Msg::Job(Job {
        job_id: "job-1".to_string(),
        created_at: chrono::Utc::now().to_rfc3339(),
        state,
        server_text: None,
        ended: false,
    })
}

fn ended(state: JobState, generated: bool) -> Msg {
    Msg::JobEnded {
        job_id: "job-1".to_string(),
        state,
        server_text: None,
        generated,
    }
}

fn file(data: &Path, id: &str) -> PathBuf {
    store::path(data, id).unwrap()
}

fn journal(data: &Path, id: &str) -> PathBuf {
    let mut j = file(data, id).into_os_string();
    j.push("-journal");
    j.into()
}

#[test]
fn deletes_an_unfinished_recording_30_days_after_stop_and_keeps_it_at_29() {
    let data = tempfile::tempdir().unwrap();
    drop(stopped(data.path(), OLD));

    assert_eq!(sweep(data.path(), at(STOP) + 29 * DAY, idle), 0);
    assert!(file(data.path(), OLD).is_file());

    assert_eq!(sweep(data.path(), at(STOP) + 30 * DAY, idle), 1);
    assert!(!file(data.path(), OLD).exists());
}

#[test]
fn deletes_the_journal_with_the_file() {
    let data = tempfile::tempdir().unwrap();
    drop(stopped(data.path(), OLD));
    std::fs::write(journal(data.path(), OLD), [0u8; 10]).unwrap();

    assert_eq!(sweep(data.path(), at(STOP) + 30 * DAY, idle), 1);
    assert!(!file(data.path(), OLD).exists());
    assert!(!journal(data.path(), OLD).exists());
}

#[test]
fn a_recording_without_stop_counts_from_its_last_step() {
    let data = tempfile::tempdir().unwrap();
    let writer = started(data.path(), OLD, START);
    writer.write(step(1, 60.0)).unwrap();
    writer.write(step(2, 7200.0)).unwrap();
    drop(writer);
    let last_step = at(START) + Duration::from_secs(7200);

    assert_eq!(sweep(data.path(), last_step + 30 * DAY - DAY / 24, idle), 0);
    assert_eq!(sweep(data.path(), last_step + 30 * DAY, idle), 1);
}

#[test]
fn a_recording_without_stop_or_step_counts_from_start() {
    let data = tempfile::tempdir().unwrap();
    drop(started(data.path(), OLD, START));

    assert_eq!(sweep(data.path(), at(START) + 30 * DAY - DAY / 24, idle), 0);
    assert_eq!(sweep(data.path(), at(START) + 30 * DAY, idle), 1);
}

#[test]
fn a_broken_file_counts_from_its_modification_time() {
    let data = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(data.path().join(store::DIR)).unwrap();
    std::fs::write(file(data.path(), OLD), vec![7u8; 4096]).unwrap();
    let modified = at(START);
    std::fs::File::options()
        .write(true)
        .open(file(data.path(), OLD))
        .unwrap()
        .set_modified(modified)
        .unwrap();

    assert_eq!(sweep(data.path(), modified + 29 * DAY, idle), 0);
    assert!(file(data.path(), OLD).is_file());
    assert_eq!(sweep(data.path(), modified + 30 * DAY, idle), 1);
    assert!(!file(data.path(), OLD).exists());
}

#[test]
fn keeps_generated_recordings_even_when_a_later_job_failed() {
    let data = tempfile::tempdir().unwrap();
    let done = stopped(data.path(), OLD);
    done.write(job(JobState::Queued)).unwrap();
    done.write(ended(JobState::Completed, true)).unwrap();
    drop(done);
    let failed = stopped(data.path(), NEW);
    failed.write(job(JobState::Queued)).unwrap();
    failed.write(ended(JobState::Completed, true)).unwrap();
    failed.write(job(JobState::Queued)).unwrap();
    failed.write(ended(JobState::Failed, false)).unwrap();
    drop(failed);

    assert_eq!(sweep(data.path(), at(STOP) + 365 * DAY, idle), 0);
    assert!(file(data.path(), OLD).is_file());
    assert!(file(data.path(), NEW).is_file());
}

#[test]
fn deletes_a_never_generated_recording_whose_job_failed() {
    let data = tempfile::tempdir().unwrap();
    let writer = stopped(data.path(), OLD);
    writer.write(job(JobState::Queued)).unwrap();
    writer.write(ended(JobState::Failed, false)).unwrap();
    drop(writer);

    assert_eq!(sweep(data.path(), at(STOP) + 30 * DAY, idle), 1);
}

#[test]
fn keeps_a_file_from_a_newer_app_and_one_without_a_recording_row() {
    let data = tempfile::tempdir().unwrap();
    drop(stopped(data.path(), OLD));
    let conn = store::open(data.path(), OLD).unwrap();
    conn.pragma_update(None, "user_version", 99).unwrap();
    drop(conn);
    drop(store::open(data.path(), NEW).unwrap());

    assert_eq!(sweep(data.path(), SystemTime::now() + 365 * DAY, idle), 0);
    assert!(file(data.path(), OLD).is_file());
    assert!(file(data.path(), NEW).is_file());
}

#[test]
fn keeps_a_recording_whose_start_does_not_parse() {
    let data = tempfile::tempdir().unwrap();
    drop(started(data.path(), OLD, "not a time"));

    assert_eq!(sweep(data.path(), SystemTime::now() + 365 * DAY, idle), 0);
    assert!(file(data.path(), OLD).is_file());
}

#[test]
fn skips_a_recording_whose_job_runs_whatever_its_age() {
    let data = tempfile::tempdir().unwrap();
    let writer = stopped(data.path(), OLD);
    writer.write(job(JobState::Processing)).unwrap();
    drop(writer);

    assert_eq!(sweep(data.path(), at(STOP) + 365 * DAY, idle), 0);
    assert!(file(data.path(), OLD).is_file());
}

#[test]
fn skips_a_busy_recording_whatever_its_age() {
    let data = tempfile::tempdir().unwrap();
    drop(stopped(data.path(), OLD));
    drop(stopped(data.path(), NEW));

    let deleted = sweep(data.path(), at(STOP) + 365 * DAY, |id| id == OLD);

    assert_eq!(deleted, 1);
    assert!(file(data.path(), OLD).is_file());
    assert!(!file(data.path(), NEW).exists());
}

#[test]
fn an_empty_or_missing_data_folder_deletes_nothing() {
    let data = tempfile::tempdir().unwrap();
    assert_eq!(sweep(data.path(), SystemTime::now(), idle), 0);
}

fn age_file(data: &Path, id: &str, modified: SystemTime) {
    std::fs::File::options()
        .write(true)
        .open(file(data, id))
        .unwrap()
        .set_modified(modified)
        .unwrap();
}

#[test]
fn keeps_a_locked_file_whatever_its_age() {
    let data = tempfile::tempdir().unwrap();
    drop(stopped(data.path(), OLD));
    age_file(data.path(), OLD, at(START));
    let lock = rusqlite::Connection::open(file(data.path(), OLD)).unwrap();
    lock.execute_batch("BEGIN EXCLUSIVE;").unwrap();

    assert_eq!(sweep(data.path(), at(START) + 365 * DAY, idle), 0);
    assert!(file(data.path(), OLD).is_file());

    lock.execute_batch("ROLLBACK;").unwrap();
    drop(lock);
    assert_eq!(sweep(data.path(), at(STOP) + 29 * DAY, idle), 0);
    assert!(file(data.path(), OLD).is_file());
}

#[test]
fn keeps_a_database_that_cannot_be_read_whatever_its_age() {
    let data = tempfile::tempdir().unwrap();
    drop(stopped(data.path(), OLD));
    let conn = store::open(data.path(), OLD).unwrap();
    conn.pragma_update(None, "user_version", -5).unwrap();
    drop(conn);
    age_file(data.path(), OLD, at(START));

    assert_eq!(sweep(data.path(), at(START) + 365 * DAY, idle), 0);
    assert!(file(data.path(), OLD).is_file());
}

#[test]
fn keeps_a_recording_whose_job_cannot_be_read_at_deletion() {
    let data = tempfile::tempdir().unwrap();
    drop(stopped(data.path(), OLD));
    let lock = rusqlite::Connection::open(file(data.path(), OLD)).unwrap();
    lock.execute_batch("BEGIN EXCLUSIVE;").unwrap();

    assert!(delete_unless_job_may_run(data.path(), OLD, false).is_err());
    assert!(file(data.path(), OLD).is_file());

    lock.execute_batch("ROLLBACK;").unwrap();
    drop(lock);
    assert!(delete_unless_job_may_run(data.path(), OLD, false).is_ok());
    assert!(!file(data.path(), OLD).exists());
}
