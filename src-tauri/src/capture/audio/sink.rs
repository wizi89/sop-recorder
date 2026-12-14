//! Where the narration goes: the recording file, in chunks of about a second
//! (ADR-0007).

use std::sync::Arc;

use super::{to_pcm, TARGET_SAMPLE_RATE};
use crate::store::{Msg, NarrationChunk, Writer};

/// Samples per narration chunk: one second.
const CHUNK: usize = TARGET_SAMPLE_RATE as usize;

pub enum AudioSink {
    Store(Arc<Writer>),
}

impl AudioSink {
    /// For the log.
    pub(super) fn label(&self) -> String {
        "the recording file".into()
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
pub(super) struct Out {
    writer: Arc<Writer>,
    chunker: Chunker,
}

impl Out {
    pub(super) fn create(sink: &AudioSink) -> Result<Out, String> {
        let AudioSink::Store(writer) = sink;
        Ok(Out {
            writer: writer.clone(),
            chunker: Chunker::default(),
        })
    }

    /// Resampled output from the callback. A chunk is sent without waiting,
    /// so the audio thread never blocks on the disk.
    pub(super) fn write(&mut self, samples: impl IntoIterator<Item = f32>) {
        for chunk in self.chunker.push(samples.into_iter().map(to_pcm)) {
            drop(self.writer.send(Msg::Narration(chunk)));
        }
    }

    /// At Stop: write the tail. Chunks reach the writer in order, so a Stop
    /// sent after this lands after every chunk.
    pub(super) fn finish(mut self) -> Result<(), String> {
        match self.chunker.finish() {
            Some(tail) => self
                .writer
                .write(Msg::Narration(tail))
                .map_err(|e| format!("Narration not saved: {e}")),
            None => Ok(()),
        }
    }
}
