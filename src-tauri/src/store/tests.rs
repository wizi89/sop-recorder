//! The recording store through its public interface only: `open`, `Writer`
//! and `read`, on a temporary data folder.

use super::*;

const ID: &str = "6f1c2b9e-3d4a-4c5b-9e8f-0a1b2c3d4e5f";

fn pragmas(conn: &Connection) -> (String, i64, i64, i64) {
    let get =
        |name: &str| conn.pragma_query_value(None, name, |r| r.get::<_, rusqlite::types::Value>(0));
    let text = |v: rusqlite::types::Value| match v {
        rusqlite::types::Value::Text(t) => t,
        other => panic!("not text: {other:?}"),
    };
    let int = |v: rusqlite::types::Value| match v {
        rusqlite::types::Value::Integer(i) => i,
        other => panic!("not an integer: {other:?}"),
    };
    (
        text(get("journal_mode").unwrap()),
        int(get("synchronous").unwrap()),
        int(get("secure_delete").unwrap()),
        int(get("page_size").unwrap()),
    )
}

#[test]
fn a_new_and_a_reopened_file_run_with_the_adr_pragmas() {
    let data = tempfile::tempdir().unwrap();
    let expected = ("delete".to_string(), 2, 1, 65536);

    let conn = open(data.path(), ID).unwrap();
    assert_eq!(pragmas(&conn), expected, "new file");
    drop(conn);

    let conn = open(data.path(), ID).unwrap();
    assert_eq!(pragmas(&conn), expected, "reopened file");
    assert!(data.path().join(DIR).join(format!("{ID}.sqlite")).is_file());
}

fn user_version(conn: &Connection) -> i64 {
    conn.pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap()
}

/// A file made outside the store, as an older or newer app would have left it.
fn synthetic_file(data_dir: &std::path::Path, sql: &str) -> std::path::PathBuf {
    let path = path(data_dir, ID).unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    Connection::open(&path).unwrap().execute_batch(sql).unwrap();
    path
}

#[test]
fn a_new_file_gets_the_current_schema_version() {
    let data = tempfile::tempdir().unwrap();
    let conn = open(data.path(), ID).unwrap();
    assert_eq!(user_version(&conn), 1);
}

#[test]
fn a_newer_file_is_refused_with_the_update_message_and_left_untouched() {
    let data = tempfile::tempdir().unwrap();
    let path = synthetic_file(
        data.path(),
        "CREATE TABLE future (a); INSERT INTO future VALUES (1); PRAGMA user_version = 2;",
    );
    let before = std::fs::read(&path).unwrap();

    let err = open(data.path(), ID).unwrap_err();

    assert!(matches!(err, Error::TooNew), "{err:?}");
    assert_eq!(
        err.to_string(),
        "Diese Aufnahme wurde mit einer neueren Version erstellt. Bitte aktualisiere die App."
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn an_older_file_is_migrated_forward() {
    let data = tempfile::tempdir().unwrap();
    synthetic_file(
        data.path(),
        "CREATE TABLE leftover (a); PRAGMA user_version = 0;",
    );

    let conn = open(data.path(), ID).unwrap();

    assert_eq!(user_version(&conn), 1);
}

#[test]
fn a_migration_that_fails_part_way_leaves_the_older_file_as_it_was() {
    let data = tempfile::tempdir().unwrap();
    // A table the migration creates already exists, so its CREATE fails after
    // the ones before it ran: one transaction means none of them stays.
    synthetic_file(
        data.path(),
        "CREATE TABLE narration_chunk (a); PRAGMA user_version = 0;",
    );

    assert!(open(data.path(), ID).is_err());

    let raw = Connection::open(path(data.path(), ID).unwrap()).unwrap();
    assert_eq!(user_version(&raw), 0);
    let tables: Vec<String> = raw
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(tables, ["narration_chunk"]);
}

use crate::capture::screenshot::MarkerBox;
use crate::capture::unrecorded::{UnrecordedWindow, Visit};
use crate::output::job::JobState;
use crate::output::step_meta::{CaptureScope, PasswordCheck, StepMeta};

fn started() -> Recording {
    Recording {
        id: ID.to_string(),
        title: "Rechnung anlegen".to_string(),
        started_at: "2026-12-13T09:30:00+01:00".to_string(),
        stopped_at: None,
        capture_settings: r#"{"capture_area":"window","mask_passwords":true}"#.to_string(),
        state: RecordingState::Recording,
        generated: false,
        guide_folder: None,
    }
}

/// A step whose screenshot is `size` bytes that occur nowhere else in the
/// file: the step number and a running counter.
fn step(number: u32, size: usize) -> Step {
    Step {
        meta: StepMeta {
            order: number,
            timestamp_seconds: 1.5 * number as f64,
            click_x: Some(100 + number as i32),
            click_y: Some(-20),
            trigger: "click".to_string(),
            marker_box: Some(MarkerBox {
                x0: 90,
                y0: 10,
                x1: 130,
                y1: 50,
            }),
            capture_scope: CaptureScope::MonitorFallback,
            password_check: PasswordCheck::Flagged,
            window_list_partial: number % 2 == 0,
        },
        screenshot: (0..size)
            .map(|i| (i as u32 ^ (number << 24)).to_le_bytes()[i % 4] ^ 0xA5)
            .collect(),
    }
}

fn keypress(number: u32) -> Step {
    let mut step = step(number, 1000);
    step.meta.trigger = "enter".to_string();
    step.meta.click_x = None;
    step.meta.click_y = None;
    step.meta.marker_box = None;
    step.meta.capture_scope = CaptureScope::Window;
    step.meta.password_check = PasswordCheck::Off;
    step
}

fn writer(data: &tempfile::TempDir) -> Writer {
    Writer::spawn(open(data.path(), ID).unwrap()).unwrap()
}

#[test]
fn a_recording_written_through_the_writer_reads_back_unchanged() {
    let data = tempfile::tempdir().unwrap();
    let writer = writer(&data);
    let (one, two, four) = (step(1, 5000), keypress(2), step(4, 200_000));
    let visits = [
        Visit {
            window: UnrecordedWindow::App("Registrierungs-Editor".to_string()),
            start_seconds: 3.0,
            end_seconds: 4.5,
        },
        Visit {
            window: UnrecordedWindow::SecurityPrompt,
            start_seconds: 6.0,
            end_seconds: 7.0,
        },
        Visit {
            window: UnrecordedWindow::UnknownApp,
            start_seconds: 8.0,
            end_seconds: 8.25,
        },
    ];
    let chunk = |offset: u64| NarrationChunk {
        sample_offset: offset,
        samples: (0..16_000)
            .map(|i| (i as i16).wrapping_mul(7) ^ offset as i16)
            .collect(),
    };
    let job = Job {
        job_id: "job-42".to_string(),
        created_at: "2026-12-13T09:40:00+01:00".to_string(),
        state: JobState::Failed,
        server_text: Some("PII-Prüfung hat abgelehnt".to_string()),
    };

    writer.write(Msg::Start(started())).unwrap();
    // Capture threads can deliver out of step-number order.
    writer.write(Msg::Step(four.clone())).unwrap();
    writer.write(Msg::Step(one.clone())).unwrap();
    writer.write(Msg::Step(two.clone())).unwrap();
    writer.write(Msg::Narration(chunk(16_000))).unwrap();
    writer.write(Msg::Narration(chunk(0))).unwrap();
    for visit in &visits {
        writer.write(Msg::Unrecorded(visit.clone())).unwrap();
    }
    writer
        .write(Msg::Boxes {
            step: 4,
            boxes: vec![[0, 0, 10, 10], [5, 5, 1, 1]],
        })
        .unwrap();
    writer
        .write(Msg::Boxes {
            step: 4,
            boxes: vec![[20, 30, 40, 50], [1, 2, 3, 4]],
        })
        .unwrap();
    writer
        .write(Msg::Stop {
            stopped_at: "2026-12-13T09:35:00+01:00".to_string(),
        })
        .unwrap();
    writer.write(Msg::Job(job.clone())).unwrap();
    writer
        .write(Msg::GuideFolder(
            "2026-12-13 09-30 Rechnung anlegen".to_string(),
        ))
        .unwrap();

    // Committed means another connection sees it, with the writer still open.
    let conn = open(data.path(), ID).unwrap();
    assert_eq!(
        read::recording(&conn).unwrap(),
        Some(Recording {
            stopped_at: Some("2026-12-13T09:35:00+01:00".to_string()),
            state: RecordingState::Stopped,
            guide_folder: Some("2026-12-13 09-30 Rechnung anlegen".to_string()),
            ..started()
        })
    );
    assert_eq!(
        read::steps(&conn).unwrap(),
        [one.meta.clone(), two.meta.clone(), four.meta.clone()]
    );
    for s in [&one, &two, &four] {
        assert_eq!(
            read::screenshot(&conn, s.meta.order).unwrap().as_deref(),
            Some(&s.screenshot[..])
        );
    }
    assert_eq!(read::screenshot(&conn, 3).unwrap(), None);
    assert_eq!(
        read::boxes(&conn, 4).unwrap(),
        [[20, 30, 40, 50], [1, 2, 3, 4]]
    );
    assert_eq!(read::boxes(&conn, 1).unwrap(), Vec::<[i64; 4]>::new());
    assert_eq!(read::unrecorded(&conn).unwrap(), visits);
    assert_eq!(read::narration(&conn).unwrap(), [chunk(0), chunk(16_000)]);
    assert_eq!(read::job(&conn).unwrap(), Some(job));
}
