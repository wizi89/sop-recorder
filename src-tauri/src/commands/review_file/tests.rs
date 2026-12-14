use super::*;
use crate::capture::unrecorded::{UnrecordedWindow, Visit};
use crate::output::step_meta::{CaptureScope, PasswordCheck, StepMeta};
use crate::store::fixture::{started, ID};
use crate::store::{Msg, Step};

fn step(number: u32, scope: CaptureScope) -> Step {
    Step {
        meta: StepMeta {
            order: number,
            timestamp_seconds: 2.0 * number as f64,
            click_x: Some(10),
            click_y: Some(20),
            trigger: "click".to_string(),
            marker_box: None,
            capture_scope: scope,
            password_check: PasswordCheck::Ok,
            window_list_partial: number == 3,
        },
        screenshot: vec![number as u8; 64],
    }
}

/// A stopped recording with steps 1 to 3 and one visit to an unrecorded
/// window, in a temporary data folder.
fn recording() -> tempfile::TempDir {
    let data = tempfile::tempdir().unwrap();
    let writer = started(data.path());
    writer
        .write(Msg::Step(step(1, CaptureScope::Window)))
        .unwrap();
    writer
        .write(Msg::Step(step(2, CaptureScope::MonitorFallback)))
        .unwrap();
    writer
        .write(Msg::Step(step(3, CaptureScope::Window)))
        .unwrap();
    writer
        .write(Msg::Unrecorded(Visit {
            window: UnrecordedWindow::App("KeePass".to_string()),
            start_seconds: 2.5,
            end_seconds: 3.5,
        }))
        .unwrap();
    writer
        .write(Msg::Stop {
            stopped_at: "2026-12-13T10:05:00+01:00".to_string(),
        })
        .unwrap();
    data
}

#[test]
fn the_steps_their_records_and_the_limbos_read_back() {
    let data = recording();
    let steps = steps_in(data.path(), ID).unwrap();
    assert_eq!(steps.iter().map(|s| s.step).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(steps[1].capture_scope, CaptureScope::MonitorFallback);
    assert!(steps[2].window_list_partial && !steps[0].window_list_partial);
    assert_eq!(steps[1].timestamp_seconds, 4.0);
    assert_eq!(screenshot_in(data.path(), ID, 2).unwrap(), vec![2u8; 64]);
    assert!(screenshot_in(data.path(), ID, 9).is_err());
    let visits = unrecorded_in(data.path(), ID).unwrap();
    assert_eq!(visits.len(), 1);
    assert_eq!(visits[0].window, UnrecordedWindow::App("KeePass".into()));
}

#[test]
fn boxes_are_in_the_file_after_a_reopen_and_reset_removes_them() {
    let data = recording();
    assert_eq!(
        save_boxes_in(data.path(), ID, 2, vec![[1, 2, 3, 4], [5, 6, 7, 8]]).unwrap(),
        vec![[1, 2, 3, 4], [5, 6, 7, 8]]
    );
    save_boxes_in(data.path(), ID, 3, vec![[0, 0, 9, 9]]).unwrap();
    // Every call opens the file anew, as after a restart.
    let loaded = boxes_in(data.path(), ID).unwrap();
    assert_eq!(loaded.steps[&2], vec![[1, 2, 3, 4], [5, 6, 7, 8]]);
    assert_eq!(loaded.steps[&3], vec![[0, 0, 9, 9]]);
    assert!(!loaded.steps.contains_key(&1));
    assert!(loaded.leftover_steps.is_empty() && loaded.unreadable.is_none());

    reset_boxes_in(data.path(), ID).unwrap();
    assert!(boxes_in(data.path(), ID).unwrap().steps.is_empty());
}

#[test]
fn a_step_deletion_takes_its_screenshot_and_boxes_and_keeps_the_numbers() {
    let data = recording();
    save_boxes_in(data.path(), ID, 2, vec![[1, 1, 2, 2]]).unwrap();
    save_boxes_in(data.path(), ID, 3, vec![[3, 3, 2, 2]]).unwrap();
    delete_step_in(data.path(), ID, 2).unwrap();

    let steps = steps_in(data.path(), ID).unwrap();
    assert_eq!(steps.iter().map(|s| s.step).collect::<Vec<_>>(), [1, 3]);
    assert!(screenshot_in(data.path(), ID, 2).is_err());
    let loaded = boxes_in(data.path(), ID).unwrap();
    assert_eq!(loaded.steps.keys().copied().collect::<Vec<_>>(), [3]);
    let conn = crate::store::open(data.path(), ID).unwrap();
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM redaction WHERE step = 2", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(rows, 0);
    assert!(delete_step_in(data.path(), ID, 2).is_err());
}

#[test]
fn verwerfen_deletes_the_file_and_a_missing_one_is_never_recreated() {
    let data = recording();
    let file = crate::store::path(data.path(), ID).unwrap();
    assert!(file.is_file());
    delete_recording_in(data.path(), ID).unwrap();
    assert!(!file.exists());
    assert_eq!(steps_in(data.path(), ID).unwrap_err(), GONE);
    assert_eq!(boxes_in(data.path(), ID).unwrap_err(), GONE);
    assert!(save_boxes_in(data.path(), ID, 1, vec![[0, 0, 1, 1]]).is_err());
    assert!(!file.exists());
    // Already gone counts as deleted.
    delete_recording_in(data.path(), ID).unwrap();
}

#[test]
fn verwerfen_deletes_a_broken_file_and_its_journal_without_opening_it() {
    let data = tempfile::tempdir().unwrap();
    let file = crate::store::path(data.path(), ID).unwrap();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, [7u8; 512]).unwrap();
    let mut journal = file.clone().into_os_string();
    journal.push("-journal");
    std::fs::write(&journal, [0u8; 16]).unwrap();
    delete_recording_in(data.path(), ID).unwrap();
    assert!(!file.exists());
    assert!(!std::path::Path::new(&journal).exists());
}

#[test]
fn a_file_from_a_newer_app_is_refused_with_the_update_message() {
    let data = recording();
    let conn = crate::store::open(data.path(), ID).unwrap();
    conn.pragma_update(None, "user_version", 99).unwrap();
    drop(conn);
    let update = crate::store::Error::TooNew.to_string();
    assert_eq!(steps_in(data.path(), ID).unwrap_err(), update);
    assert_eq!(boxes_in(data.path(), ID).unwrap_err(), update);
    assert_eq!(
        save_boxes_in(data.path(), ID, 1, vec![[0, 0, 1, 1]]).unwrap_err(),
        update
    );
    assert_eq!(delete_step_in(data.path(), ID, 1).unwrap_err(), update);
}

#[test]
fn an_id_that_is_not_a_uuid_is_refused() {
    let data = recording();
    assert!(steps_in(data.path(), "../x").is_err());
    assert!(delete_recording_in(data.path(), "../x").is_err());
}

fn session(id: &str, status: RecordingStatus) -> AppState {
    let state = AppState::default();
    *state
        .recording_status
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = status;
    *state
        .current_session
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(crate::state::ActiveRecording {
        output_dir: PathBuf::new(),
        steps: None,
        recording_id: Some(id.to_string()),
        guide_title: String::new(),
        audio_handle: None,
        input_hook: None,
        stop_flag: None,
        in_flight: None,
        step_counter: None,
        failed_captures: None,
        password_watch: None,
        unrecorded_watch: None,
    });
    state
}

#[test]
fn verwerfen_is_refused_while_recording_or_stopping_and_allowed_once_stopped() {
    let data = recording();
    let dir = data.path();
    let recording = session(ID, RecordingStatus::Recording);
    assert!(refuse_while_recording_or_job_runs(&recording, dir, ID).is_err());
    // The same id written another way names the same file.
    assert!(refuse_while_recording_or_job_runs(&recording, dir, &ID.to_uppercase()).is_err());

    // A Stop in progress still names the recording; a finished one does not,
    // although the status stays Processing until a guide is generated.
    let stopping = session(ID, RecordingStatus::Processing);
    assert!(refuse_while_recording_or_job_runs(&stopping, dir, ID).is_err());
    crate::commands::recording::stopped(&stopping.current_session);
    assert!(refuse_while_recording_or_job_runs(&stopping, dir, ID).is_ok());
}

/// Recording `ID`, stopped, its job `state` handed off `created_at`.
fn with_job(state: crate::output::job::JobState, created_at: &str) -> tempfile::TempDir {
    let data = recording();
    let writer = Writer::spawn(crate::store::open(data.path(), ID).unwrap()).unwrap();
    writer
        .write(Msg::Job(crate::store::Job {
            job_id: "job-1".into(),
            created_at: created_at.into(),
            state,
            server_text: None,
            ended: false,
        }))
        .unwrap();
    data
}

fn fresh() -> String {
    chrono::Utc::now().to_rfc3339()
}

#[test]
fn review_edit_and_verwerfen_are_refused_while_the_job_runs() {
    use crate::output::job::JobState;
    let idle = AppState::default();
    for state in [JobState::Queued, JobState::Processing] {
        let data = with_job(state, &fresh());
        assert_eq!(
            refuse_while_recording_or_job_runs(&idle, data.path(), ID).unwrap_err(),
            JOB_RUNS
        );
    }
}

#[test]
fn an_ended_old_or_generated_job_refuses_nothing() {
    use crate::output::job::JobState;
    let idle = AppState::default();
    for state in [JobState::Completed, JobState::Failed] {
        let data = with_job(state, &fresh());
        assert!(refuse_while_recording_or_job_runs(&idle, data.path(), ID).is_ok());
    }
    // Handed off more than a week ago: the catch-up no longer follows it.
    let old = chrono::Utc::now() - chrono::Duration::days(8);
    let data = with_job(JobState::Processing, &old.to_rfc3339());
    assert!(refuse_while_recording_or_job_runs(&idle, data.path(), ID).is_ok());
    // A guide generated but not saved keeps `processing` and never locks it.
    let data = with_job(JobState::Processing, &fresh());
    let writer = Writer::spawn(crate::store::open(data.path(), ID).unwrap()).unwrap();
    writer
        .write(Msg::JobEnded {
            job_id: "job-1".into(),
            state: JobState::Processing,
            server_text: None,
            generated: true,
        })
        .unwrap();
    drop(writer);
    assert!(refuse_while_recording_or_job_runs(&idle, data.path(), ID).is_ok());
    // No job, and no file at all: nothing to refuse.
    let data = recording();
    assert!(refuse_while_recording_or_job_runs(&idle, data.path(), ID).is_ok());
    delete_recording_in(data.path(), ID).unwrap();
    assert!(refuse_while_recording_or_job_runs(&idle, data.path(), ID).is_ok());
    assert!(!crate::store::path(data.path(), ID).unwrap().exists());
}

#[test]
fn a_recording_sent_again_is_refused_while_its_new_job_runs() {
    use crate::output::job::JobState;
    let idle = AppState::default();
    let data = with_job(JobState::Completed, &fresh());
    let writer = Writer::spawn(crate::store::open(data.path(), ID).unwrap()).unwrap();
    writer
        .write(Msg::Job(crate::store::Job {
            job_id: "job-2".into(),
            created_at: fresh(),
            state: JobState::Processing,
            server_text: None,
            ended: false,
        }))
        .unwrap();
    drop(writer);
    assert_eq!(
        refuse_while_recording_or_job_runs(&idle, data.path(), ID).unwrap_err(),
        JOB_RUNS
    );
}

#[test]
fn a_job_handed_off_more_than_an_hour_ahead_of_the_clock_refuses_nothing() {
    use crate::output::job::JobState;
    let idle = AppState::default();
    let ahead = |minutes| (chrono::Utc::now() + chrono::Duration::minutes(minutes)).to_rfc3339();
    let data = with_job(JobState::Processing, &ahead(30));
    assert_eq!(
        refuse_while_recording_or_job_runs(&idle, data.path(), ID).unwrap_err(),
        JOB_RUNS
    );
    let data = with_job(JobState::Processing, &ahead(61));
    assert!(refuse_while_recording_or_job_runs(&idle, data.path(), ID).is_ok());
}

#[test]
fn verwerfen_of_the_recording_under_review_deletes_it_and_releases_the_hold() {
    let data = recording();
    let dir = data.path();
    let file = crate::store::path(dir, ID).unwrap();
    let state = AppState::default();
    // The same id written another way names the same file.
    set_under_review(&state, Some(ID.to_uppercase()));
    delete_checked(&state, dir, ID, false).unwrap();
    assert!(!file.exists());
    assert!(!under_review(&state, ID));
}

#[test]
fn verwerfen_that_fails_keeps_the_recording_under_review_held() {
    let data = recording();
    let dir = data.path();
    let file = crate::store::path(dir, ID).unwrap();
    // A file that cannot be removed: a directory where the recording was.
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    let state = AppState::default();
    set_under_review(&state, Some(ID.into()));
    assert!(delete_checked(&state, dir, ID, false).is_err());
    assert!(under_review(&state, ID));
}

#[test]
fn verwerfen_of_the_recording_under_review_is_refused_while_it_is_sent() {
    let data = recording();
    let dir = data.path();
    let file = crate::store::path(dir, ID).unwrap();
    let state = AppState::default();
    set_under_review(&state, Some(ID.into()));
    assert_eq!(delete_checked(&state, dir, ID, true).unwrap_err(), SENDING);
    assert!(file.exists());
    assert!(under_review(&state, ID));
    // The review screen still reads and edits its own recording.
    assert!(refuse_while_recording_or_job_runs(&state, dir, ID).is_ok());
}

#[test]
fn another_recording_under_review_refuses_nothing() {
    let data = recording();
    let state = AppState::default();
    set_under_review(&state, Some(uuid::Uuid::new_v4().to_string()));
    delete_checked(&state, data.path(), ID, false).unwrap();
}
