//! A started recording file, for the tests of the parts that write to it.

use std::path::Path;

use super::{open, Msg, Recording, RecordingState, Writer};

pub const ID: &str = "0b8e7a52-6d1f-4c3e-9a2b-5f4d3c2b1a09";

/// The writer of recording `ID` in `data_dir`, Start already written.
pub fn started(data_dir: &Path) -> Writer {
    let writer = Writer::spawn(open(data_dir, ID).unwrap()).unwrap();
    writer
        .write(Msg::Start(Recording {
            id: ID.to_string(),
            title: "SOP 2026-12-13 10-00-00".to_string(),
            started_at: "2026-12-13T10:00:00+01:00".to_string(),
            stopped_at: None,
            capture_settings: r#"{"capture_area":"window","mask_passwords":true}"#.to_string(),
            state: RecordingState::Recording,
            generated: false,
            guide_folder: None,
            upload_key: None,
        }))
        .unwrap();
    writer
}
