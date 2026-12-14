//! A recording's store: one SQLite file per recording, `recordings/<id>.sqlite`
//! in the data folder (ADR-0007). `open` gives a connection with the file's
//! pragmas set and its schema current; one `Writer` per recording owns the
//! connection that writes; `read` is what the screens and the upload read back.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::output::job::JobState;
use crate::output::step_meta::StepMeta;

pub mod read;
mod schema;
mod writer;

pub use writer::{Msg, Writer};

/// Boxes per step number, as the review screen reads them.
pub type Boxes = std::collections::BTreeMap<u32, Vec<crate::capture::screenshot::PixelBox>>;

/// The data folder's subfolder that holds the recording files.
pub const DIR: &str = "recordings";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The file's schema version is newer than this app knows (ADR-0007 point 1).
    #[error(
        "Diese Aufnahme wurde mit einer neueren Version erstellt. Bitte aktualisiere die App."
    )]
    TooNew,
    /// A negative `user_version`, which no app writes.
    #[error("Unbekannte Version der Aufnahme: {0}")]
    UnknownVersion(i64),
    #[error("Ungültige Aufnahme-ID: {0}")]
    BadId(String),
    /// Undo with no step left, or a step deletion of a number not stored.
    #[error("Diesen Schritt gibt es in der Aufnahme nicht.")]
    NoStep,
    /// A change to the recording's row before `Msg::Start` wrote it.
    #[error("Die Aufnahme wurde nicht gestartet.")]
    NotStarted,
    /// A job's end for a job that is no longer the recording's: it was
    /// handed off again since.
    #[error("Die Aufnahme wurde inzwischen erneut gesendet.")]
    Superseded,
    /// The writer thread is gone, so the message was never written.
    #[error("Die Aufnahme kann nicht mehr gespeichert werden.")]
    WriterStopped,
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// The recording's own row: what Start set, and what changed since.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    pub id: String,
    pub title: String,
    /// Start, ISO 8601.
    pub started_at: String,
    /// Stop, ISO 8601; `None` while recording, or after a crash before Stop.
    pub stopped_at: Option<String>,
    /// The capture settings at Start, as JSON.
    pub capture_settings: String,
    pub state: RecordingState,
    /// The server finished a job for it once (ADR-0007 point 3). The writer
    /// sets it with the job update that says so, and never clears it.
    pub generated: bool,
    /// The guide folder Generate made for it, once there is one.
    pub guide_folder: Option<String>,
    /// The upload key of the current send: written before the first request,
    /// sent on every attempt and re-send, and cleared when that send's job
    /// completes or fails, or when a review edit (boxes, reset, a deleted
    /// step) changes what is sent, so the next send gets a new one. A job
    /// that ends still `processing` keeps it.
    pub upload_key: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordingState {
    Recording,
    Stopped,
}

/// One step as captured: its metadata (`meta.order` is the step number) and
/// its screenshot's bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub meta: StepMeta,
    pub screenshot: Vec<u8>,
}

/// About a second of narration: 16-bit mono samples, starting `sample_offset`
/// samples into the recording.
#[derive(Debug, Clone, PartialEq)]
pub struct NarrationChunk {
    pub sample_offset: u64,
    pub samples: Vec<i16>,
}

/// The generation job the recording was handed off to.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub job_id: String,
    /// When the upload was handed off, ISO 8601.
    pub created_at: String,
    pub state: JobState,
    /// The server's text about the job (a failed job's `error`), kept as is.
    pub server_text: Option<String>,
    /// The server finished the job, whether or not its guide was saved: a
    /// job kept `processing` after an unsaved guide no longer runs.
    pub ended: bool,
}

/// An enum's serde name, the text it is stored as.
fn to_text<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => text,
        other => unreachable!("not a unit enum: {other:?}"),
    }
}

/// The enum stored as `text` in column `column`.
fn from_text<T: DeserializeOwned>(column: usize, text: String) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(text)).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, e.into())
    })
}

/// Where the recording `id` lives in `data_dir`. The id must be a UUID, so it
/// can never name a path outside `recordings/`.
pub fn path(data_dir: &Path, id: &str) -> Result<PathBuf, Error> {
    let id = uuid::Uuid::parse_str(id).map_err(|_| Error::BadId(id.to_string()))?;
    Ok(data_dir.join(DIR).join(format!("{id}.sqlite")))
}

/// Open the recording `id` in `data_dir`, creating its file if it does not
/// exist yet. A file of an older schema version is migrated forward; a newer
/// one is refused with `Error::TooNew` and left untouched.
///
/// `synchronous`, `secure_delete` and `foreign_keys` belong to the connection,
/// not the file, so they are set on every open. `page_size` takes effect only
/// before the file's first table and is a no-op on an existing file.
pub fn open(data_dir: &Path, id: &str) -> Result<Connection, Error> {
    let path = path(data_dir, id)?;
    fs::create_dir_all(data_dir.join(DIR))?;
    let conn = Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch(
        "PRAGMA synchronous = FULL;
         PRAGMA secure_delete = ON;
         PRAGMA foreign_keys = ON;
         PRAGMA page_size = 65536;",
    )?;
    let version = schema::version(&conn)?;
    conn.pragma_update_and_check(None, "journal_mode", "DELETE", |_| Ok(()))?;
    schema::migrate(&conn, version)?;
    Ok(conn)
}

/// The file of recording `id` is definitely not a recording any more: not a
/// SQLite database, or one SQLite finds corrupt. Opened read-only, with no
/// busy wait and no migration, so a lock, an I/O error or a file that is fine
/// but unreadable to this app gives `false` (retention keeps it).
pub fn is_corrupt(data_dir: &Path, id: &str) -> bool {
    let Ok(path) = path(data_dir, id) else {
        return false;
    };
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
    let Ok(conn) = Connection::open_with_flags(path, flags) else {
        return false;
    };
    if conn.busy_timeout(std::time::Duration::ZERO).is_err() {
        return false;
    }
    match conn.query_row("PRAGMA quick_check", [], |row| row.get::<_, String>(0)) {
        Ok(result) => result != "ok",
        Err(e) => matches!(
            e.sqlite_error_code(),
            Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)
        ),
    }
}

#[cfg(test)]
pub mod fixture;
#[cfg(test)]
mod tests;
