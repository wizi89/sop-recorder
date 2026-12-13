//! A recording into its file (ADR-0007), through the sinks the capture
//! threads, the audio callback and the unrecorded-window watch write to.

use super::*;
use crate::capture::audio::Chunker;
use crate::capture::unrecorded::{Log, UnrecordedWindow};
use crate::store::{self, fixture, Msg};

fn step(sink: &StepSink, number: u32) -> Result<SavedStep, String> {
    save_step(
        sink,
        screenshot::HeldStep::blank(32, 24),
        &[],
        (step_meta::PasswordCheck::Off, false),
        &at(number),
    )
}

fn at(number: u32) -> StepTrigger {
    StepTrigger {
        step_num: number,
        timestamp_seconds: 1.5 * number as f64,
        click_pos: Some((10, 20)),
        trigger: "mouse_click",
    }
}

fn integrity(conn: &rusqlite::Connection) -> String {
    conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn a_step_goes_to_the_file_with_its_metadata_and_a_png() {
    let data = tempfile::tempdir().unwrap();
    let sink = StepSink::Store(Arc::new(fixture::started(data.path())));
    step(&sink, 1).unwrap();
    let conn = store::open(data.path(), fixture::ID).unwrap();
    let steps = store::read::steps(&conn).unwrap();
    assert_eq!(steps.len(), 1);
    assert_eq!(
        (steps[0].order, steps[0].timestamp_seconds, steps[0].click_x),
        (1, 1.5, Some(10))
    );
    assert_eq!(steps[0].trigger, "mouse_click");
    let png = store::read::screenshot(&conn, 1).unwrap().unwrap();
    assert!(png.starts_with(b"\x89PNG"), "not a PNG");
}

#[test]
fn undo_removes_the_last_steps_row_and_screenshot_from_the_file() {
    let data = tempfile::tempdir().unwrap();
    let sink = StepSink::Store(Arc::new(fixture::started(data.path())));
    step(&sink, 1).unwrap();
    step(&sink, 2).unwrap();
    delete_step(&sink, 2).unwrap();
    let conn = store::open(data.path(), fixture::ID).unwrap();
    let numbers: Vec<u32> = store::read::steps(&conn)
        .unwrap()
        .iter()
        .map(|s| s.order)
        .collect();
    assert_eq!(numbers, [1]);
    assert_eq!(store::read::screenshot(&conn, 2).unwrap(), None);
    // A step that is not there (a failed last capture) stays an error, so
    // undo rolls its counter back as it does with the folder.
    assert!(delete_step(&sink, 2).is_err());
}

#[test]
fn a_writer_stopped_mid_recording_leaves_a_sound_file_with_everything_committed() {
    let data = tempfile::tempdir().unwrap();
    let writer = Arc::new(fixture::started(data.path()));
    let sink = StepSink::Store(writer.clone());
    for n in 1..=3 {
        step(&sink, n).unwrap();
    }
    let mut chunker = Chunker::default();
    for chunk in chunker.push(std::iter::repeat_n(7, 40_000)) {
        drop(writer.send(Msg::Narration(chunk)));
    }
    let mut log = Log::to_store(writer.clone());
    log.foreground(2.0, Some(UnrecordedWindow::UnknownApp));
    log.foreground(3.0, None);
    // The app ends without Stop: the writer goes with what it was sent.
    drop((sink, log));
    drop(Arc::try_unwrap(writer).ok().expect("one writer left"));

    let conn = store::open(data.path(), fixture::ID).unwrap();
    assert_eq!(integrity(&conn), "ok");
    assert_eq!(store::read::steps(&conn).unwrap().len(), 3);
    let offsets: Vec<u64> = store::read::narration(&conn)
        .unwrap()
        .iter()
        .map(|c| c.sample_offset)
        .collect();
    assert_eq!(offsets, [0, 16_000]);
    assert_eq!(store::read::unrecorded(&conn).unwrap().len(), 1);
    let recording = store::read::recording(&conn).unwrap().unwrap();
    assert_eq!(recording.stopped_at, None);
    assert_eq!(recording.state, store::RecordingState::Recording);
}

#[test]
fn a_recording_without_a_microphone_has_no_narration_and_is_otherwise_complete() {
    let data = tempfile::tempdir().unwrap();
    let writer = Arc::new(fixture::started(data.path()));
    let sink = StepSink::Store(writer.clone());
    step(&sink, 1).unwrap();
    stop_file(&writer, "2026-12-13T10:05:00+01:00").unwrap();

    let conn = store::open(data.path(), fixture::ID).unwrap();
    assert_eq!(store::read::narration(&conn).unwrap(), vec![]);
    assert_eq!(store::read::steps(&conn).unwrap().len(), 1);
    let recording = store::read::recording(&conn).unwrap().unwrap();
    assert_eq!(
        recording.stopped_at.as_deref(),
        Some("2026-12-13T10:05:00+01:00")
    );
    assert_eq!(recording.state, store::RecordingState::Stopped);
}

#[test]
fn with_the_folder_a_step_is_a_png_and_its_sidecar_and_undo_deletes_both() {
    let dir = tempfile::tempdir().unwrap();
    let sink = StepSink::Folder(dir.path().to_path_buf());
    let saved = step(&sink, 1).unwrap();
    finish_step(&sink, &step_meta_of(&saved, &at(1)));
    assert!(dir.path().join("step_01.png").is_file());
    assert!(dir.path().join("step_01.json").is_file());
    delete_step(&sink, 1).unwrap();
    assert!(!dir.path().join("step_01.png").exists());
    assert!(!dir.path().join("step_01.json").exists());
}
