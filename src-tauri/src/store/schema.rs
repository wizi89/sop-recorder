//! The file's schema and its version in `PRAGMA user_version` (ADR-0007
//! point 1). Version 1 may still change until v0.22.0 ships: no file exists in
//! the wild before it.

use rusqlite::{Connection, Transaction, TransactionBehavior};

use super::Error;

/// `MIGRATIONS[v]` takes a file from version `v` to `v + 1`.
const MIGRATIONS: &[&str] = &[V1];

/// The schema version this app writes.
pub const CURRENT: i64 = MIGRATIONS.len() as i64;

/// The single-row tables (`recording`, `job`) carry `one = 1` as their key.
/// Screenshots and narration samples are the last column of their row, so a
/// query that does not select them never reads their overflow pages.
const V1: &str = "
CREATE TABLE recording (
    one INTEGER PRIMARY KEY CHECK (one = 1),
    id TEXT NOT NULL,
    title TEXT NOT NULL,
    started_at TEXT NOT NULL,
    stopped_at TEXT,
    capture_settings TEXT NOT NULL,
    state TEXT NOT NULL,
    generated INTEGER NOT NULL DEFAULT 0,
    guide_folder TEXT,
    upload_key TEXT
);
CREATE TABLE step (
    number INTEGER PRIMARY KEY,
    timestamp_seconds REAL NOT NULL,
    click_x INTEGER,
    click_y INTEGER,
    trigger TEXT NOT NULL,
    marker_x0 INTEGER,
    marker_y0 INTEGER,
    marker_x1 INTEGER,
    marker_y1 INTEGER,
    capture_scope TEXT NOT NULL,
    password_check TEXT NOT NULL,
    window_list_partial INTEGER NOT NULL,
    screenshot BLOB NOT NULL
);
CREATE TABLE redaction (
    step INTEGER NOT NULL REFERENCES step (number) ON DELETE CASCADE,
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    w INTEGER NOT NULL,
    h INTEGER NOT NULL,
    CHECK (w > 0 AND h > 0)
);
CREATE INDEX redaction_step ON redaction (step);
CREATE TABLE unrecorded_window (
    kind TEXT NOT NULL,
    name TEXT,
    start_seconds REAL NOT NULL,
    end_seconds REAL NOT NULL
);
CREATE TABLE job (
    one INTEGER PRIMARY KEY CHECK (one = 1),
    job_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    state TEXT NOT NULL,
    server_text TEXT,
    ended INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE narration_chunk (
    sample_offset INTEGER PRIMARY KEY,
    samples BLOB NOT NULL
);
";

/// The file's schema version, read before anything is written, so a newer
/// file is refused untouched.
pub fn version(conn: &Connection) -> Result<usize, Error> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version > CURRENT {
        return Err(Error::TooNew);
    }
    usize::try_from(version).map_err(|_| Error::UnknownVersion(version))
}

/// Bring a file at `version` to `CURRENT` in one transaction, so a failed
/// migration leaves it as it was.
pub fn migrate(conn: &Connection, version: usize) -> Result<(), Error> {
    if version == MIGRATIONS.len() {
        return Ok(());
    }
    let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
    for migration in &MIGRATIONS[version..] {
        tx.execute_batch(migration)?;
    }
    tx.pragma_update(None, "user_version", CURRENT)?;
    tx.commit()?;
    Ok(())
}
