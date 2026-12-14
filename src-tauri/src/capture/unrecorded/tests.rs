use super::*;

const HIGH: u32 = 0x3000;

fn app(name: &str) -> UnrecordedWindow {
    UnrecordedWindow::App(name.into())
}

#[test]
fn a_higher_level_is_unrecorded_and_an_equal_or_lower_one_is_not() {
    assert!(is_unrecorded(Some(HIGH), MEDIUM_LEVEL));
    assert!(!is_unrecorded(Some(MEDIUM_LEVEL), MEDIUM_LEVEL));
    assert!(!is_unrecorded(Some(0x1000), MEDIUM_LEVEL));
    // The recorder itself runs with the same rights: nothing is unrecorded.
    assert!(!is_unrecorded(Some(HIGH), HIGH));
}

#[test]
fn a_level_that_cannot_be_read_counts_as_unrecorded() {
    assert!(is_unrecorded(None, MEDIUM_LEVEL));
    assert!(is_unrecorded(None, HIGH));
}

#[test]
fn the_security_prompt_is_unrecorded_unless_the_recorder_runs_as_system() {
    assert!(is_unrecorded(Some(SYSTEM_LEVEL), HIGH));
    assert!(!is_unrecorded(Some(SYSTEM_LEVEL), SYSTEM_LEVEL));
}

/// A log into a fresh recording file, and a reader of its visits.
fn file_log() -> (tempfile::TempDir, Log) {
    let data = tempfile::tempdir().unwrap();
    let writer = std::sync::Arc::new(crate::store::fixture::started(data.path()));
    (data, Log::to_store(writer))
}

fn visits(data: &tempfile::TempDir) -> Vec<Visit> {
    use crate::store::{self, fixture};
    let conn = store::open(data.path(), fixture::ID).unwrap();
    store::read::unrecorded(&conn).unwrap()
}

#[test]
fn each_visit_is_written_when_it_ends() {
    let (data, mut log) = file_log();
    assert!(!log.foreground(1.0, None));
    assert!(log.foreground(2.0, Some(UnrecordedWindow::SecurityPrompt)));
    // Nothing is written while the visit is still open.
    assert_eq!(visits(&data), vec![]);
    assert!(log.foreground(5.0, Some(app("Setup"))));
    // The same app coming to the front again continues the visit.
    assert!(log.foreground(6.0, Some(app("Setup"))));
    assert!(!log.foreground(9.5, None));
    assert_eq!(
        visits(&data),
        vec![
            Visit {
                window: UnrecordedWindow::SecurityPrompt,
                start_seconds: 2.0,
                end_seconds: 5.0
            },
            Visit {
                window: app("Setup"),
                start_seconds: 5.0,
                end_seconds: 9.5
            },
        ]
    );
}

/// A stub of `watch.rs`'s `classify`: "regedit" runs as administrator,
/// "switcher" (the Alt+Tab switcher) at the recorder's level.
fn classify_stub(window: &str) -> Option<UnrecordedWindow> {
    (window == "regedit").then(|| app("regedit"))
}

#[test]
fn a_late_event_for_a_normal_window_keeps_the_visit_open_while_an_unrecorded_one_is_in_front() {
    let (data, mut log) = file_log();
    let event = deciding_window("regedit", Some("regedit"));
    assert!(log.foreground(3.6676, classify_stub(event)));
    // The switcher's event arrives after regedit's, while regedit is in front.
    let event = deciding_window("switcher", Some("regedit"));
    assert!(log.foreground(3.6691, classify_stub(event)));
    assert_eq!(visits(&data), vec![]);
}

#[test]
fn with_nothing_in_front_the_event_window_decides() {
    assert_eq!(deciding_window("regedit", None), "regedit");
    assert_eq!(deciding_window("switcher", None), "switcher");
}
