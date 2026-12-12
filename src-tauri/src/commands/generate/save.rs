//! Saving a finished guide into its recording folder.

use std::path::Path;
use tauri::Emitter;

use crate::network::{export, sse};
use crate::output::markdown;

/// Save the guide's markdown and the server's PDF into `output_path`.
pub(super) async fn save_result(
    app: &tauri::AppHandle,
    access_token: &str,
    result: &sse::SSEResultPayload,
    api_url: Option<&str>,
    api_base: &str,
    output_path: &Path,
) -> Result<(), String> {
    // Save markdown
    markdown::save_markdown(output_path, &result.markdown)
        .map_err(|e| format!("Failed to save markdown: {}", e))?;

    // The PDF is the server's. Without it the guide is still complete -- on
    // the server and as markdown here -- so a missing PDF does not fail the
    // generation. There used to be a local fallback, but it only found fonts
    // on Windows: on macOS it turned this case into a failed generation.
    let _ = app.emit(
        "sse:status",
        sse::SSEStatusPayload {
            message: "PDF wird heruntergeladen...".into(),
        },
    );

    match result.pdf_url.as_deref() {
        Some(pdf_url) => {
            match export::download_pdf(access_token, pdf_url, api_url, api_base, output_path).await
            {
                Ok(export::PdfOutcome::Saved) => log::info!(
                    "Server PDF downloaded to {}",
                    output_path.join("guide.pdf").display()
                ),
                Ok(export::PdfOutcome::NotFound) => {
                    log::warn!("Server has no PDF for this guide (404); no PDF saved")
                }
                Err(e) => log::warn!("Server PDF download failed ({}); no PDF saved", e),
            }
        }
        None => log::warn!("No pdf_url in result; no PDF saved"),
    }

    Ok(())
}
