//! What a recording file sends (ADR-0007 point 2): the narration as a WAV
//! file, its screenshots and their step records, and the guide's title.

use std::path::Path;

use crate::capture::audio;
use crate::network::upload::UploadScreenshot;
use crate::output::step_meta::StepMeta;
use crate::store::{self, read, NarrationChunk};

/// What an upload sends, built once for every attempt.
pub(super) struct Inputs {
    pub title: String,
    /// The WAV file's bytes.
    pub audio: Vec<u8>,
    pub screenshots: Vec<UploadScreenshot>,
    /// The per-step metadata, one per screenshot.
    pub steps: Option<Vec<StepMeta>>,
}

/// What the recording `id` in `data_dir` sends.
pub(super) fn inputs(data_dir: &Path, id: &str) -> Result<Inputs, String> {
    let conn = crate::commands::review_file::open_existing(data_dir, id)?;
    let text = |e: store::Error| e.to_string();
    let recording = read::recording(&conn)
        .map_err(text)?
        .ok_or("Die Aufnahme wurde nicht gestartet.")?;
    let steps = read::steps(&conn).map_err(text)?;
    log::info!("generate: {} step(s) from recording {id}", steps.len());
    if steps.is_empty() {
        return Err("No screenshots found".into());
    }
    let screenshots = super::redact::build_file_screenshots(&conn, &steps)?;
    let audio = wav(&read::narration(&conn).map_err(text)?)?;
    Ok(Inputs {
        title: recording.title,
        audio,
        screenshots,
        // Both come from the same rows, so they always pair one to one.
        steps: Some(steps),
    })
}

/// The narration as a WAV file in the recording format, each chunk at its
/// sample offset and any gap silent; one second of silence without chunks
/// (a recording without a microphone). A chunk ending past what a
/// WAV file can hold is refused, so a damaged offset cannot exhaust memory.
pub(super) fn wav(chunks: &[NarrationChunk]) -> Result<Vec<u8>, String> {
    let mut samples = match chunks {
        [] => vec![0; audio::TARGET_SAMPLE_RATE as usize],
        _ => Vec::new(),
    };
    for chunk in chunks {
        let start = usize::try_from(chunk.sample_offset).map_err(|e| e.to_string())?;
        let end = start
            .checked_add(chunk.samples.len())
            .filter(|&end| end <= MAX_SAMPLES)
            .ok_or("The narration is longer than a WAV file can hold")?;
        if samples.len() < end {
            samples.resize(end, 0);
        }
        samples[start..end].copy_from_slice(&chunk.samples);
    }
    let mut out = std::io::Cursor::new(Vec::new());
    let mut writer =
        hound::WavWriter::new(&mut out, audio::wav_spec()).map_err(|e| e.to_string())?;
    for sample in samples {
        writer.write_sample(sample).map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// The most 16-bit samples a WAV file holds: its data size is a `u32`, less
/// the header.
const MAX_SAMPLES: usize = (u32::MAX as usize - 44) / 2;

#[cfg(test)]
mod tests;
