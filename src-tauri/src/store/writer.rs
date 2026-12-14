//! The one thread per recording that owns the connection that writes
//! (ADR-0007 point 1). Capture threads, the audio callback and the
//! unrecorded-window watch send it messages; each is one transaction, and the
//! sender learns whether it was committed.

use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use rusqlite::{params, Connection, Params, Transaction, TransactionBehavior};

use super::{to_text, Error, Job, NarrationChunk, Recording, RecordingState, Step};
use crate::capture::screenshot::PixelBox;
use crate::capture::unrecorded::{UnrecordedWindow, Visit};
use crate::output::job::JobState;

/// A change to the recording.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Start: the recording's row. Once per file.
    Start(Recording),
    Step(Step),
    Narration(NarrationChunk),
    Unrecorded(Visit),
    /// Undo during a recording: the step with the highest number goes, for good.
    Undo,
    Stop {
        stopped_at: String,
    },
    /// The redactions of step `step`, replacing the ones it had.
    Boxes {
        step: u32,
        boxes: Vec<PixelBox>,
    },
    /// The review screen's reset: every redaction of the recording goes.
    ResetBoxes,
    /// A step deletion on the review screen: the step and its redactions go.
    DeleteStep(u32),
    /// The handed-off job, replacing the one before.
    Job(Job),
    /// How the job `job_id` ended (it is marked `ended`), if it is still the
    /// recording's job; a
    /// newer hand-off is left alone and the message fails with
    /// `Error::Superseded`. `generated`: the server finished it, whether or
    /// not the guide was saved (ADR-0007 point 3).
    JobEnded {
        job_id: String,
        state: JobState,
        server_text: Option<String>,
        generated: bool,
    },
    GuideFolder(String),
    /// The recording's title: the saved guide's.
    Title(String),
    /// The upload key of a new send, written before its first request.
    UploadKey(String),
}

type Reply = mpsc::Sender<Result<(), Error>>;

pub struct Writer {
    tx: Option<mpsc::Sender<(Msg, Reply)>>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    /// Start the writer thread; it owns `conn` until the `Writer` is dropped.
    pub fn spawn(conn: Connection) -> std::io::Result<Writer> {
        let (tx, rx) = mpsc::channel::<(Msg, Reply)>();
        let thread = thread::Builder::new()
            .name("recording-writer".into())
            .spawn(move || {
                let mut conn = conn;
                for (msg, reply) in rx {
                    let _ = reply.send(apply(&mut conn, msg));
                }
            })?;
        Ok(Writer {
            tx: Some(tx),
            thread: Some(thread),
        })
    }

    /// Send `msg` without waiting. The receiver gets `Ok` once it is
    /// committed, or the error that rolled it back; it is disconnected if the
    /// writer thread is gone.
    pub fn send(&self, msg: Msg) -> mpsc::Receiver<Result<(), Error>> {
        let (reply, result) = mpsc::channel();
        if let Some(tx) = &self.tx {
            let _ = tx.send((msg, reply));
        }
        result
    }

    /// Send `msg` and wait until it is committed or rolled back.
    pub fn write(&self, msg: Msg) -> Result<(), Error> {
        self.send(msg).recv().unwrap_or(Err(Error::WriterStopped))
    }
}

impl Drop for Writer {
    /// Waits for the messages already sent, so they are written before the
    /// connection closes.
    fn drop(&mut self) {
        drop(self.tx.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Write `msg` in one transaction; an error rolls all of it back.
fn apply(conn: &mut Connection, msg: Msg) -> Result<(), Error> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    match msg {
        Msg::Start(r) => {
            tx.execute(
                "INSERT INTO recording (one, id, title, started_at, stopped_at, capture_settings,
                                        state, generated, guide_folder, upload_key)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    r.id,
                    r.title,
                    r.started_at,
                    r.stopped_at,
                    r.capture_settings,
                    to_text(&r.state),
                    r.generated,
                    r.guide_folder,
                    r.upload_key
                ],
            )?;
        }
        Msg::Step(s) => {
            let m = &s.meta;
            let marker = m.marker_box.map(|b| [b.x0, b.y0, b.x1, b.y1]);
            let corner = |i: usize| marker.map(|c| c[i]);
            tx.execute(
                "INSERT INTO step (number, timestamp_seconds, click_x, click_y, trigger,
                                   marker_x0, marker_y0, marker_x1, marker_y1,
                                   capture_scope, password_check, window_list_partial, screenshot)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    m.order,
                    m.timestamp_seconds,
                    m.click_x,
                    m.click_y,
                    m.trigger,
                    corner(0),
                    corner(1),
                    corner(2),
                    corner(3),
                    to_text(&m.capture_scope),
                    to_text(&m.password_check),
                    m.window_list_partial,
                    s.screenshot
                ],
            )?;
        }
        Msg::Narration(c) => {
            let offset = i64::try_from(c.sample_offset)
                .map_err(|_| rusqlite::Error::ToSqlConversionFailure("sample offset".into()))?;
            let bytes: Vec<u8> = c.samples.iter().flat_map(|s| s.to_le_bytes()).collect();
            tx.execute(
                "INSERT INTO narration_chunk (sample_offset, samples) VALUES (?1, ?2)",
                params![offset, bytes],
            )?;
        }
        Msg::Unrecorded(v) => {
            let (kind, name) = match &v.window {
                UnrecordedWindow::App(name) => ("app", Some(name.as_str())),
                UnrecordedWindow::UnknownApp => ("unknown_app", None),
                UnrecordedWindow::SecurityPrompt => ("security_prompt", None),
            };
            tx.execute(
                "INSERT INTO unrecorded_window (kind, name, start_seconds, end_seconds)
                 VALUES (?1, ?2, ?3, ?4)",
                params![kind, name, v.start_seconds, v.end_seconds],
            )?;
        }
        Msg::Undo => {
            let deleted = tx.execute(
                "DELETE FROM step WHERE number = (SELECT MAX(number) FROM step)",
                [],
            )?;
            if deleted == 0 {
                return Err(Error::NoStep);
            }
        }
        Msg::Stop { stopped_at } => update_recording(
            &tx,
            "UPDATE recording SET stopped_at = ?1, state = ?2",
            params![stopped_at, to_text(&RecordingState::Stopped)],
        )?,
        Msg::Boxes { step, boxes } => {
            tx.execute("DELETE FROM redaction WHERE step = ?1", params![step])?;
            for [x, y, w, h] in boxes {
                tx.execute(
                    "INSERT INTO redaction (step, x, y, w, h) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![step, x, y, w, h],
                )?;
            }
            clear_upload_key(&tx)?;
        }
        Msg::ResetBoxes => {
            tx.execute("DELETE FROM redaction", [])?;
            clear_upload_key(&tx)?;
        }
        Msg::DeleteStep(number) => {
            if tx.execute("DELETE FROM step WHERE number = ?1", params![number])? == 0 {
                return Err(Error::NoStep);
            }
            clear_upload_key(&tx)?;
        }
        Msg::Job(job) => {
            tx.execute(
                "INSERT INTO job (one, job_id, created_at, state, server_text, ended)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (one) DO UPDATE SET job_id = excluded.job_id,
                     created_at = excluded.created_at, state = excluded.state,
                     server_text = excluded.server_text, ended = excluded.ended",
                params![
                    job.job_id,
                    job.created_at,
                    to_text(&job.state),
                    job.server_text,
                    job.ended
                ],
            )?;
            if job.state == JobState::Completed {
                update_recording(&tx, "UPDATE recording SET generated = 1", [])?;
            }
        }
        Msg::JobEnded {
            job_id,
            state,
            server_text,
            generated,
        } => {
            let changed = tx.execute(
                "UPDATE job SET state = ?1, server_text = ?2, ended = 1 WHERE job_id = ?3",
                params![to_text(&state), server_text, job_id],
            )?;
            if changed == 0 {
                return Err(Error::Superseded);
            }
            if generated {
                update_recording(&tx, "UPDATE recording SET generated = 1", [])?;
            }
            // The send's job completed or failed: a send after this one is a
            // new one. A job that ends still processing keeps the key.
            if state != JobState::Processing {
                update_recording(&tx, "UPDATE recording SET upload_key = NULL", [])?;
            }
        }
        Msg::GuideFolder(folder) => update_recording(
            &tx,
            "UPDATE recording SET guide_folder = ?1",
            params![folder],
        )?,
        Msg::Title(title) => {
            update_recording(&tx, "UPDATE recording SET title = ?1", params![title])?
        }
        Msg::UploadKey(key) => {
            update_recording(&tx, "UPDATE recording SET upload_key = ?1", params![key])?
        }
    }
    tx.commit()?;
    Ok(())
}

/// What is sent changed (a redaction, a deleted step): the next send is a new
/// one, so the server cannot answer it with a job made from the old content.
fn clear_upload_key(tx: &Transaction) -> Result<(), Error> {
    tx.execute("UPDATE recording SET upload_key = NULL", [])?;
    Ok(())
}

/// Change the recording's row, which Start must have written.
fn update_recording(tx: &Transaction, sql: &str, params: impl Params) -> Result<(), Error> {
    if tx.execute(sql, params)? == 0 {
        return Err(Error::NotStarted);
    }
    Ok(())
}
