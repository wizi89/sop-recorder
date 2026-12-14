//! Undo during a recording: deleting the last step.

use super::*;

/// Delete the most recently captured screenshot from the active session.
///
/// Returns the new screenshot count after deletion. Emits a
/// `recording:step_deleted` Tauri event with the new count so the React
/// capture counter hook can decrement the UI.
///
/// Errors if:
/// - there is no active recording
/// - the step counter is at 0 (nothing to delete)
/// - a screenshot capture is currently in-flight (racy, reject)
#[tauri::command]
pub async fn delete_last_screenshot(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<u32, String> {
    let session_guard = state
        .current_session
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let session = session_guard.as_ref().ok_or("Keine aktive Aufnahme.")?;

    // Refuse if a capture is currently being written to disk.
    if let Some(flight) = session.in_flight.as_ref() {
        if flight.load(Ordering::SeqCst) > 0 {
            return Err("Aufnahme läuft, bitte einen Moment warten.".into());
        }
    }

    let counter = session
        .step_counter
        .as_ref()
        .ok_or("Sitzung hat keinen Schritt-Zähler.")?;
    let current = counter.load(Ordering::SeqCst);
    if current == 0 {
        return Err("Keine Aufnahmen zum Rückgängigmachen.".into());
    }

    let steps = session.steps.as_ref().ok_or("Keine aktive Aufnahme.")?;

    // Decrement first, then delete the step. If the delete fails, roll back
    // the counter so the next capture lands on the correct step number.
    let new_count = counter.fetch_sub(1, Ordering::SeqCst) - 1;
    match super::sink::delete_step(steps, current) {
        Ok(()) => {
            let _ = app.emit("recording:step_deleted", new_count);
            Ok(new_count)
        }
        Err(e) => {
            // Roll back the counter so the next capture still numbers correctly.
            counter.fetch_add(1, Ordering::SeqCst);
            Err(e)
        }
    }
}
