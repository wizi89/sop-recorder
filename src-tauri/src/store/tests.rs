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
