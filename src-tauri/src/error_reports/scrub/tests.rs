use super::*;

// One test per rule, each fed a log line shape that exists in the codebase
// today.

fn scrubber() -> Scrubber {
    Scrubber::new(
        Some(PathBuf::from("/Users/anna")),
        Some("/Users/anna/Documents/cogniclone Workflows".to_string()),
        Some(DATA_DIR.to_string()),
    )
}

const DATA_DIR: &str = "/Users/anna/Library/Application Support/com.cogniclone.app";
const ID: &str = "3f2b8c1e-9d4a-4e6b-8c2f-1a5e7d9b0c34";

#[test]
fn recording_directory_loses_the_guide_title() {
    // commands/recording.rs:239
    let line = "[2026-09-03][12:00:01][INFO] Recording started: \
/Users/anna/Documents/cogniclone Workflows/Urlaubsantrag stellen 2026-09-03 12-00-00";
    let out = scrubber().scrub(line);
    assert!(!out.contains("Urlaubsantrag"));
    assert!(!out.contains("stellen"));
    assert!(!out.contains("/Users/anna"));
    assert!(out.ends_with("<Anleitungsverzeichnis>/<Aufnahme>"));
}

#[test]
fn a_guide_folder_loses_its_whole_title() {
    // commands/generate/save.rs: the PDF path in a recording file's guide folder.
    let line = "Server PDF downloaded to /Users/anna/Documents/cogniclone Workflows/\
2026-12-13 14-05 Urlaubsantrag stellen/guide.pdf";
    let out = scrubber().scrub(line);
    assert_eq!(
        out,
        "Server PDF downloaded to <Anleitungsverzeichnis>/<Aufnahme>/guide.pdf"
    );
}

#[test]
fn a_windows_guide_folder_in_quotes_loses_its_whole_title() {
    let s = Scrubber::new(
        Some(PathBuf::from(r"C:\Users\anna")),
        Some(r"C:\Users\anna\Documents\Anleitungen".to_string()),
        None,
    );
    let line = r#"open "C:\Users\anna\Documents\Anleitungen\2026-12-13 14-05 Urlaubsantrag stellen" failed"#;
    assert_eq!(
        s.scrub(line),
        r#"open "<Anleitungsverzeichnis>\<Aufnahme>" failed"#
    );
}

#[test]
fn a_guide_title_with_an_apostrophe_loses_its_whole_title() {
    let line = "Markdown saved: /Users/anna/Documents/cogniclone Workflows/\
2026-12-13 14-05 Don't panic/guide.md";
    assert_eq!(
        scrubber().scrub(line),
        "Markdown saved: <Anleitungsverzeichnis>/<Aufnahme>/guide.md"
    );
}

#[test]
fn a_recording_file_path_loses_the_data_folder_and_the_id() {
    let line = format!("generate: cannot open {DATA_DIR}/recordings/{ID}.sqlite: locked");
    let out = scrubber().scrub(&line);
    assert_eq!(
        out,
        "generate: cannot open <Datenordner>/recordings/<Aufnahme-ID>.sqlite: locked"
    );
}

#[test]
fn a_windows_recording_file_path_loses_the_id() {
    let s = Scrubber::new(
        Some(PathBuf::from(r"C:\Users\anna")),
        None,
        Some(r"C:\Users\anna\AppData\Local\com.cogniclone.app".to_string()),
    );
    let line =
        format!(r"open C:\Users\anna\AppData\Local\com.cogniclone.app\recordings\{ID}.sqlite");
    assert_eq!(
        s.scrub(&line),
        r"open <Datenordner>\recordings\<Aufnahme-ID>.sqlite"
    );
}

#[test]
fn a_bare_recording_id_is_removed() {
    // commands/review_file.rs:124, commands/generate/file_job.rs:95
    let out = scrubber().scrub(&format!("review: step 3 deleted from recording {ID}"));
    assert_eq!(out, "review: step 3 deleted from recording <Aufnahme-ID>");
    let out = scrubber().scrub(&format!("generate: job j-1 ended, Recording {ID}: gone"));
    assert_eq!(
        out,
        "generate: job j-1 ended, Recording <Aufnahme-ID>: gone"
    );
}

#[test]
fn a_recording_listing_line_loses_the_id() {
    // commands/recordings.rs:198
    let out = scrubber().scrub(&format!("recordings: {ID} cannot be read: bad header"));
    assert_eq!(out, "recordings: <Aufnahme-ID> cannot be read: bad header");
}

#[test]
fn a_uuid_that_is_no_recording_id_survives() {
    let line = format!("generate: handed off as job {ID}");
    assert_eq!(scrubber().scrub(&line), line);
}

#[test]
fn home_directory_outside_the_output_dir_becomes_a_tilde() {
    // capture/audio.rs:198, when the output dir has been moved elsewhere.
    let line = "Audio recording started: /Users/anna/Library/Caches/rec.wav";
    let out = scrubber().scrub(line);
    assert_eq!(out, "Audio recording started: ~/Library/Caches/rec.wav");
}

#[test]
fn an_email_address_becomes_a_placeholder() {
    let line = "Anmeldung fehlgeschlagen für anna.mueller@kunde-gmbh.de";
    let out = scrubber().scrub(line);
    assert!(!out.contains("anna.mueller"));
    assert!(out.contains("<E-Mail>"));
}

#[test]
fn a_bearer_token_is_removed() {
    let line = "GET /quota Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.abc";
    let out = scrubber().scrub(line);
    assert!(!out.contains("eyJhbGci"));
    assert!(out.contains("Bearer <entfernt>"));
}

#[test]
fn token_values_in_an_upload_error_body_are_removed() {
    // network/upload.rs:110
    let line = "Upload failed: 401 Unauthorized - \
{\"access_token\":\"eyJhbGciOi.secret\",\"refresh_token\": \"rt_9f3c\",\"error\":\"expired\"}";
    let out = scrubber().scrub(line);
    assert!(!out.contains("eyJhbGciOi.secret"));
    assert!(!out.contains("rt_9f3c"));
    assert!(out.contains("\"access_token\":\"<entfernt>\""));
    assert!(out.contains("\"refresh_token\": \"<entfernt>\""));
    // The status line and the server's error code are the diagnosis.
    assert!(out.contains("401 Unauthorized"));
    assert!(out.contains("\"error\":\"expired\""));
}

#[test]
fn an_api_key_value_is_removed() {
    let line = "settings saved {\"api_key\":\"sk-proj-abcdef123456\"}";
    let out = scrubber().scrub(line);
    assert!(!out.contains("sk-proj"));
    assert!(out.contains("\"api_key\":\"<entfernt>\""));
}

#[test]
fn cursor_coordinates_survive_scrubbing() {
    let line = "[2026-09-03][12:00:02][INFO] Click at (1284, 733) on display 1";
    assert_eq!(scrubber().scrub(line), line);
}

#[test]
fn scrubbing_without_a_configured_output_dir_still_removes_the_home() {
    let s = Scrubber::new(Some(PathBuf::from("/Users/anna")), None, None);
    assert_eq!(s.scrub("/Users/anna/x.log"), "~/x.log");
}
