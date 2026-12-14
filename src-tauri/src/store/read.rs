//! What the screens and the upload read back from a recording file, on a
//! connection of their own from `store::open`.

use rusqlite::{params, Connection, OptionalExtension, Row};

use super::{from_text, Error, Job, NarrationChunk, Recording};
use crate::capture::screenshot::{MarkerBox, PixelBox};
use crate::capture::unrecorded::{UnrecordedWindow, Visit};
use crate::output::step_meta::StepMeta;

/// The recording's row; `None` before Start wrote it.
pub fn recording(conn: &Connection) -> Result<Option<Recording>, Error> {
    let row = conn
        .query_row(
            "SELECT id, title, started_at, stopped_at, capture_settings, state, generated,
                    guide_folder, upload_key
             FROM recording",
            [],
            |r| {
                Ok(Recording {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    started_at: r.get(2)?,
                    stopped_at: r.get(3)?,
                    capture_settings: r.get(4)?,
                    state: from_text(5, r.get(5)?)?,
                    generated: r.get(6)?,
                    guide_folder: r.get(7)?,
                    upload_key: r.get(8)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}

/// Every step's metadata, in step-number order. Screenshots are read one at a
/// time with `screenshot`.
pub fn steps(conn: &Connection) -> Result<Vec<StepMeta>, Error> {
    let mut stmt = conn.prepare(
        "SELECT number, timestamp_seconds, click_x, click_y, trigger,
                marker_x0, marker_y0, marker_x1, marker_y1,
                capture_scope, password_check, window_list_partial
         FROM step ORDER BY number",
    )?;
    let steps = stmt
        .query_map([], step_meta)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(steps)
}

fn step_meta(r: &Row) -> rusqlite::Result<StepMeta> {
    let marker: [Option<i32>; 4] = [r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?];
    let marker_box = match marker {
        [Some(x0), Some(y0), Some(x1), Some(y1)] => Some(MarkerBox { x0, y0, x1, y1 }),
        _ => None,
    };
    Ok(StepMeta {
        order: r.get(0)?,
        timestamp_seconds: r.get(1)?,
        click_x: r.get(2)?,
        click_y: r.get(3)?,
        trigger: r.get(4)?,
        marker_box,
        capture_scope: from_text(9, r.get(9)?)?,
        password_check: from_text(10, r.get(10)?)?,
        window_list_partial: r.get(11)?,
    })
}

/// The screenshot of step `number`; `None` if there is no such step.
pub fn screenshot(conn: &Connection, number: u32) -> Result<Option<Vec<u8>>, Error> {
    let bytes = conn
        .query_row(
            "SELECT screenshot FROM step WHERE number = ?1",
            params![number],
            |r| r.get(0),
        )
        .optional()?;
    Ok(bytes)
}

/// The redactions of step `number`, in the order they were drawn.
pub fn boxes(conn: &Connection, number: u32) -> Result<Vec<PixelBox>, Error> {
    let mut stmt =
        conn.prepare("SELECT x, y, w, h FROM redaction WHERE step = ?1 ORDER BY rowid")?;
    let boxes = stmt
        .query_map(params![number], |r| {
            Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?])
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(boxes)
}

/// The times an unrecorded window was in front, in the order they ended.
pub fn unrecorded(conn: &Connection) -> Result<Vec<Visit>, Error> {
    let mut stmt = conn.prepare(
        "SELECT kind, name, start_seconds, end_seconds FROM unrecorded_window ORDER BY rowid",
    )?;
    let visits = stmt
        .query_map([], |r| {
            let kind: String = r.get(0)?;
            let window = match kind.as_str() {
                "app" => UnrecordedWindow::App(r.get(1)?),
                "unknown_app" => UnrecordedWindow::UnknownApp,
                "security_prompt" => UnrecordedWindow::SecurityPrompt,
                // A kind this app does not write is an error, as for every
                // other stored enum (`from_text`), never a guess.
                _ => {
                    return Err(rusqlite::Error::FromSqlConversionFailure(
                        0,
                        rusqlite::types::Type::Text,
                        format!("unknown unrecorded window kind: {kind}").into(),
                    ))
                }
            };
            Ok(Visit {
                window,
                start_seconds: r.get(2)?,
                end_seconds: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(visits)
}

/// The narration chunks in sample order; none for a recording without a
/// microphone.
pub fn narration(conn: &Connection) -> Result<Vec<NarrationChunk>, Error> {
    let mut stmt =
        conn.prepare("SELECT sample_offset, samples FROM narration_chunk ORDER BY sample_offset")?;
    let chunks = stmt
        .query_map([], |r| {
            let offset: i64 = r.get(0)?;
            let bytes: Vec<u8> = r.get(1)?;
            Ok(NarrationChunk {
                sample_offset: u64::try_from(offset)
                    .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, offset))?,
                samples: bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| i16::from_le_bytes(*pair))
                    .collect(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(chunks)
}

/// The job the recording was last handed off to; `None` if it never was.
pub fn job(conn: &Connection) -> Result<Option<Job>, Error> {
    let job = conn
        .query_row(
            "SELECT job_id, created_at, state, server_text, ended FROM job",
            [],
            |r| {
                Ok(Job {
                    job_id: r.get(0)?,
                    created_at: r.get(1)?,
                    state: from_text(2, r.get(2)?)?,
                    server_text: r.get(3)?,
                    ended: r.get(4)?,
                })
            },
        )
        .optional()?;
    Ok(job)
}
