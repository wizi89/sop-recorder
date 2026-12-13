//! Where the narration goes: a WAV file in the recording folder, or the
//! recording file in chunks of about a second (ADR-0007).

use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::Arc;

use hound::WavWriter;

use super::{to_pcm, wav_spec, TARGET_SAMPLE_RATE};
use crate::store::{Msg, NarrationChunk, Writer};

/// Samples per narration chunk: one second.
const CHUNK: usize = TARGET_SAMPLE_RATE as usize;

pub enum AudioSink {
    Wav(PathBuf),
    Store(Arc<Writer>),
}

impl AudioSink {
    /// For the log.
    pub(super) fn label(&self) -> String {
        match self {
            AudioSink::Wav(path) => path.display().to_string(),
            AudioSink::Store(_) => "the recording file".into(),
        }
    }
}

/// Cuts the narration into one-second chunks, each with the offset of its
/// first sample since the recording started.
#[derive(Debug, Default)]
pub struct Chunker {
    offset: u64,
    buf: Vec<i16>,
}

impl Chunker {
    /// The chunks `samples` completes.
    pub fn push(&mut self, samples: impl IntoIterator<Item = i16>) -> Vec<NarrationChunk> {
        let mut chunks = Vec::new();
        for sample in samples {
            self.buf.push(sample);
            if self.buf.len() == CHUNK {
                chunks.push(self.take());
            }
        }
        chunks
    }

    /// The tail shorter than a second, at Stop; `None` when there is none.
    pub fn finish(&mut self) -> Option<NarrationChunk> {
        (!self.buf.is_empty()).then(|| self.take())
    }

    fn take(&mut self) -> NarrationChunk {
        let samples = std::mem::take(&mut self.buf);
        let chunk = NarrationChunk {
            sample_offset: self.offset,
            samples,
        };
        self.offset += chunk.samples.len() as u64;
        chunk
    }
}

/// The open sink the audio callback writes to.
pub(super) enum Out {
    Wav(WavWriter<BufWriter<File>>),
    Store {
        writer: Arc<Writer>,
        chunker: Chunker,
    },
}

impl Out {
    pub(super) fn create(sink: &AudioSink) -> Result<Out, String> {
        Ok(match sink {
            AudioSink::Wav(path) => Out::Wav(
                WavWriter::create(path, wav_spec())
                    .map_err(|e| format!("Failed to create WAV file: {}", e))?,
            ),
            AudioSink::Store(writer) => Out::Store {
                writer: writer.clone(),
                chunker: Chunker::default(),
            },
        })
    }

    /// Resampled output from the callback. A chunk is sent without waiting,
    /// so the audio thread never blocks on the disk.
    pub(super) fn write(&mut self, samples: impl IntoIterator<Item = f32>) {
        match self {
            Out::Wav(w) => {
                for sample in samples {
                    let _ = w.write_sample(to_pcm(sample));
                }
            }
            Out::Store { writer, chunker } => {
                for chunk in chunker.push(samples.into_iter().map(to_pcm)) {
                    drop(writer.send(Msg::Narration(chunk)));
                }
            }
        }
    }

    /// At Stop: finalize the WAV, or write the tail. Chunks reach the writer
    /// in order, so a Stop sent after this lands after every chunk.
    pub(super) fn finish(self) -> Result<(), String> {
        match self {
            Out::Wav(w) => w
                .finalize()
                .map_err(|e| format!("Failed to finalize WAV: {}", e)),
            Out::Store {
                writer,
                mut chunker,
            } => match chunker.finish() {
                Some(tail) => writer
                    .write(Msg::Narration(tail))
                    .map_err(|e| format!("Narration not saved: {e}")),
                None => Ok(()),
            },
        }
    }
}
