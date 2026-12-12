//! What a recording folder sends: its screenshots and their step records.

use std::path::{Path, PathBuf};

use crate::output::step_meta;

/// Every screenshot in a recording folder, in ascending step order.
///
/// Reads the directory rather than counting upward from 1. The count-and-stop
/// version this replaces ended enumeration at the first missing number, so a
/// single failed capture silently removed every later screenshot from the
/// upload -- 21 clicks shipped as one step in the 2026-09-03 test. A gap is a
/// capture that failed, not the end of the recording, and the steps after it
/// are still the user's work.
///
/// Sorting is on the parsed number, not the filename: lexicographically
/// `step_10.png` precedes `step_09.png`, which would reorder the guide the
/// moment a recording passes nine steps.
pub(super) fn collect_step_screenshots(
    screenshots_dir: &Path,
) -> Result<Vec<(u32, PathBuf)>, String> {
    let entries = std::fs::read_dir(screenshots_dir)
        .map_err(|e| format!("Failed to read {}: {}", screenshots_dir.display(), e))?;

    let mut found: Vec<(u32, PathBuf)> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            let step = step_meta::step_number(&path.file_name()?.to_string_lossy(), ".png")?;
            Some((step, path))
        })
        .collect();
    found.sort_by_key(|(step, _)| *step);

    if let Some((last, _)) = found.last() {
        let present: std::collections::HashSet<u32> = found.iter().map(|(n, _)| *n).collect();
        let missing: Vec<u32> = (1..=*last).filter(|n| !present.contains(n)).collect();
        if !missing.is_empty() {
            // The count is what tells a reader whether the recording lost work,
            // so it is stated even though the steps are recoverable.
            log::warn!(
                "generate: {} screenshot(s) present, {} missing from the sequence ({:?}) \
                 (failed capture or deleted in review); uploading what is on disk",
                found.len(),
                missing.len(),
                missing,
            );
        }
    }

    Ok(found)
}

/// The per-step metadata to send with an upload, or `None` to send none.
///
/// The server pairs `metadata.steps` to the screenshots by position and only
/// when the two lengths agree (`routes_generate.py`); it never reads `order`.
/// So a divergence has to drop the array outright -- shipping a shorter one
/// would describe every step after the divergence against the wrong image,
/// which is worse than having no per-step transcript at all.
pub(super) fn steps_for_upload(
    metas: &[step_meta::StepMeta],
    screenshot_count: usize,
) -> Option<&[step_meta::StepMeta]> {
    if metas.len() == screenshot_count && !metas.is_empty() {
        return Some(metas);
    }
    // Logged even when there are no sidecars at all: "none were readable" and
    // "there were none" look identical in the resulting guide, and the
    // 2026-09-03 test showed what silence here costs.
    log::warn!(
        "generate: alignment dropped -- {} sidecar(s) for {} screenshot(s); \
         the guide will have no per-step transcript",
        metas.len(),
        screenshot_count,
    );
    None
}
