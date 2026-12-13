//! A recording's store: one SQLite file per recording, `recordings/<id>.sqlite`
//! in the data folder (ADR-0007). `open` gives a connection with the file's
//! pragmas set and its schema current; one `Writer` per recording owns the
//! connection that writes; `read` is what the screens and the upload read back.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

mod schema;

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
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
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

#[cfg(test)]
mod tests;
