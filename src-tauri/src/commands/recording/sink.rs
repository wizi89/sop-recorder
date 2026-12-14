//! Where a recording's steps go: its recording file (ADR-0007), one
//! transaction per step. Kept out of the capture callback, which only hands a
//! step over.

use super::*;
use crate::store::{Msg, Step, Writer};
use std::path::Path;

/// Start, in the file: a new recording file in `data_dir` with the title,
/// the Start time and the capture settings the recording keeps. Returns its
/// id and its writer.
pub(super) fn start_file(
    data_dir: &Path,
    title: &str,
    settings: CaptureSettings,
) -> Result<(String, Arc<Writer>), String> {
    let id = uuid::Uuid::new_v4().to_string();
    let conn = crate::store::open(data_dir, &id).map_err(|e| e.to_string())?;
    let writer = Writer::spawn(conn).map_err(|e| e.to_string())?;
    let capture_settings = serde_json::json!({
        "capture_area": if settings.monitor_mode { "monitor" } else { "window" },
        "mask_passwords": settings.mask_passwords,
    });
    writer
        .write(Msg::Start(crate::store::Recording {
            id: id.clone(),
            title: title.to_string(),
            started_at: Local::now().to_rfc3339(),
            stopped_at: None,
            capture_settings: capture_settings.to_string(),
            state: crate::store::RecordingState::Recording,
            generated: false,
            guide_folder: None,
            upload_key: None,
        }))
        .map_err(|e| format!("Recording file not started: {e}"))?;
    Ok((id, Arc::new(writer)))
}

/// What the input event that made a step said about it.
pub struct StepTrigger {
    pub step_num: u32,
    pub timestamp_seconds: f64,
    pub click_pos: Option<(i32, i32)>,
    pub trigger: &'static str,
}

/// The step's metadata, as the recording file keeps it.
pub(super) fn step_meta_of(saved: &SavedStep, at: &StepTrigger) -> StepMeta {
    StepMeta {
        order: at.step_num,
        timestamp_seconds: at.timestamp_seconds,
        click_x: at.click_pos.map(|(x, _)| x),
        click_y: at.click_pos.map(|(_, y)| y),
        trigger: at.trigger.to_string(),
        marker_box: saved.marker_box,
        capture_scope: saved.capture_scope,
        password_check: saved.password_check,
        window_list_partial: saved.window_list_partial,
    }
}

/// Phase B after the password check: finish the masked image and write it
/// into the file with the step's metadata, in one transaction, so an error
/// there is a failed capture like any other: the step number stays a gap.
pub(super) fn save_step(
    writer: &Writer,
    held: screenshot::HeldStep,
    masks: &[Rect],
    (password_check, window_list_partial): (step_meta::PasswordCheck, bool),
    at: &StepTrigger,
) -> Result<SavedStep, String> {
    let capture_scope = held.scope;
    let (png, marker_box) = screenshot::finish_and_encode(held, at.click_pos, masks)?;
    let saved = SavedStep {
        marker_box,
        capture_scope,
        password_check,
        window_list_partial,
    };
    let step = Step {
        meta: step_meta_of(&saved, at),
        screenshot: png,
    };
    writer
        .write(Msg::Step(step))
        .map_err(|e| format!("Step not saved to the recording file: {e}"))?;
    Ok(saved)
}

/// Undo: step `number` goes. An error means it is still there (or never was),
/// and the caller rolls its counter back.
pub(super) fn delete_step(writer: &Writer, number: u32) -> Result<(), String> {
    writer
        .write(Msg::DeleteStep(number))
        .map_err(|e| format!("Undo: step {number} not deleted: {e}"))?;
    log::info!("Undo: deleted step {number} from the recording file");
    Ok(())
}

/// Stop, in the file: the Stop time and the state. The recording stays
/// unfinished.
pub(super) fn stop_file(writer: &Writer, stopped_at: &str) -> Result<(), String> {
    writer
        .write(Msg::Stop {
            stopped_at: stopped_at.to_string(),
        })
        .map_err(|e| format!("Stop not saved to the recording file: {e}"))
}

#[cfg(test)]
mod tests;
