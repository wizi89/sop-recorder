//! The audio-level poller: the live VU meter and the no-sound warning.

use super::*;
use std::sync::atomic::AtomicBool;

// Long enough that a pause before the user starts speaking is not mistaken
// for a dead microphone, short enough that they are told while the
// recording is still worth restarting.
const SILENCE_WARNING_AFTER_SECS: u32 = 5;

/// At ~10 Hz, read the latest peak level from `audio_level_atomic` and emit it,
/// until `vu_stop_flag` is set.
pub(super) fn spawn_poller(
    vu_app: tauri::AppHandle,
    audio_level_atomic: Arc<AtomicU32>,
    vu_stop_flag: Arc<AtomicBool>,
) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_millis(100));

        // A microphone the user denied does not make the stream fail: macOS
        // vends silent samples, so the recording completes and the SOP is
        // generated with an empty narration and no warning anywhere. Exact
        // zeroes are what distinguishes that from a quiet room -- a live input
        // always carries some noise floor, however small.
        let mut silent_ticks: u32 = 0;
        let mut silence_reported = false;
        const SILENCE_TICKS_BEFORE_WARNING: u32 = SILENCE_WARNING_AFTER_SECS * 10;

        loop {
            interval.tick().await;
            if vu_stop_flag.load(Ordering::SeqCst) {
                break;
            }
            let bits = audio_level_atomic.load(Ordering::Relaxed);
            let level = f32::from_bits(bits);
            let _ = vu_app.emit("recording:audio_level", level);

            if level == 0.0 {
                silent_ticks += 1;
                if silent_ticks >= SILENCE_TICKS_BEFORE_WARNING && !silence_reported {
                    silence_reported = true;
                    log::warn!(
                        "Audio has been exactly silent for {}s -- the microphone is most \
                         likely denied, and this recording will have no narration",
                        SILENCE_WARNING_AFTER_SECS
                    );
                    let _ = vu_app.emit("recording:audio_silent", ());
                }
            } else {
                // One real sample is enough to settle the question for good:
                // a granted microphone that happens to go quiet later is not
                // the failure this warns about.
                silent_ticks = 0;
            }
        }
    });
}
