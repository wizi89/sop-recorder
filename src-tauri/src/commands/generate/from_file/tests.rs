use super::*;
use crate::capture::screenshot::MarkerBox;
use crate::output::step_meta::{CaptureScope, PasswordCheck, StepMeta};
use crate::store::{fixture, Msg, Step};
use std::fs;
use tempfile::tempdir;

fn png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 210, 220, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn meta(order: u32) -> StepMeta {
    StepMeta {
        order,
        timestamp_seconds: order as f64 * 1.5,
        click_x: Some(10),
        click_y: Some(20),
        trigger: "click".into(),
        marker_box: Some(MarkerBox {
            x0: 1,
            y0: 2,
            x1: 3,
            y1: 4,
        }),
        capture_scope: CaptureScope::Window,
        password_check: PasswordCheck::Ok,
        window_list_partial: false,
    }
}

fn samples(wav: &[u8]) -> (hound::WavSpec, Vec<i16>) {
    let reader = hound::WavReader::new(std::io::Cursor::new(wav)).unwrap();
    let spec = reader.spec();
    (spec, reader.into_samples().map(Result::unwrap).collect())
}

/// The same recording twice: as a folder (steps 1 and 3, a box on step 3) and
/// as a file. Both send the same parts.
#[test]
fn a_recording_file_sends_what_an_equal_folder_sends() {
    let data = tempdir().unwrap();
    let folder = tempdir().unwrap();
    let shots = folder.path().join("screenshots");
    fs::create_dir_all(&shots).unwrap();
    let writer = fixture::started(data.path());
    for n in [1, 2, 3] {
        let bytes = png(10, 10);
        writer
            .write(Msg::Step(Step {
                meta: meta(n),
                screenshot: bytes.clone(),
            }))
            .unwrap();
        if n != 2 {
            fs::write(shots.join(format!("step_{n:02}.png")), &bytes).unwrap();
            crate::output::step_meta::write_sidecar(&shots, &meta(n)).unwrap();
        }
    }
    writer.write(Msg::DeleteStep(2)).unwrap();
    let boxes = vec![[2, 2, 3, 3]];
    writer
        .write(Msg::Boxes {
            step: 3,
            boxes: boxes.clone(),
        })
        .unwrap();
    crate::output::redactions::save_step(&shots, 3, boxes).unwrap();
    writer
        .write(Msg::Narration(NarrationChunk {
            sample_offset: 0,
            samples: vec![0; 16_000],
        }))
        .unwrap();
    drop(writer);
    fs::write(folder.path().join("recording.wav"), wav(&[]).unwrap()).unwrap();
    crate::output::pending::write_pending(folder.path(), "SOP 2026-12-13 10-00-00").unwrap();

    let file = inputs(data.path(), fixture::ID).unwrap();
    let dir = super::super::inputs::from_folder(folder.path()).unwrap();

    assert_eq!(file.title, dir.title);
    assert_eq!(file.audio, dir.audio);
    assert_eq!(file.steps, dir.steps);
    let parts = |i: &Inputs| -> Vec<(u32, Vec<u8>)> {
        i.screenshots
            .iter()
            .map(|s| (s.order, s.bytes.clone()))
            .collect()
    };
    assert_eq!(parts(&file), parts(&dir));
    assert_eq!(
        file.screenshots.iter().map(|s| s.order).collect::<Vec<_>>(),
        vec![1, 3]
    );
    assert!(file.screenshots.iter().all(|s| s.path.is_none()));
}

#[test]
fn the_boxes_of_a_step_are_burned_into_its_screenshot() {
    let data = tempdir().unwrap();
    let writer = fixture::started(data.path());
    let bytes = png(10, 10);
    writer
        .write(Msg::Step(Step {
            meta: meta(1),
            screenshot: bytes.clone(),
        }))
        .unwrap();
    writer
        .write(Msg::Boxes {
            step: 1,
            boxes: vec![[0, 0, 2, 2]],
        })
        .unwrap();
    drop(writer);

    let sent = inputs(data.path(), fixture::ID).unwrap();

    let img = image::load_from_memory(&sent.screenshots[0].bytes)
        .unwrap()
        .to_rgba8();
    assert_eq!(*img.get_pixel(0, 0), image::Rgba([0, 0, 0, 255]));
    assert_eq!(*img.get_pixel(5, 5), image::Rgba([200, 210, 220, 255]));
}

#[test]
fn an_unreadable_boxes_row_refuses_the_upload() {
    let data = tempdir().unwrap();
    let writer = fixture::started(data.path());
    writer
        .write(Msg::Step(Step {
            meta: meta(1),
            screenshot: png(4, 4),
        }))
        .unwrap();
    drop(writer);
    // A row this app does not write: text where a pixel count goes.
    crate::store::open(data.path(), fixture::ID)
        .unwrap()
        .execute(
            "INSERT INTO redaction (step, x, y, w, h) VALUES (1, 'x', 0, 1, 1)",
            [],
        )
        .unwrap();

    let refused = inputs(data.path(), fixture::ID).err().expect("refused");

    assert!(
        refused.starts_with(super::super::REDACTION_REFUSAL),
        "{refused}"
    );
}

#[test]
fn a_recording_file_without_steps_is_refused() {
    let data = tempdir().unwrap();
    drop(fixture::started(data.path()));

    assert!(inputs(data.path(), fixture::ID).is_err());
}

#[test]
fn a_recording_file_that_is_gone_is_refused_without_making_one() {
    let data = tempdir().unwrap();

    assert!(inputs(data.path(), fixture::ID).is_err());
    assert!(!crate::store::path(data.path(), fixture::ID)
        .unwrap()
        .exists());
}

#[test]
fn the_chunks_are_assembled_at_their_offsets_with_silent_gaps() {
    let wav = wav(&[
        NarrationChunk {
            sample_offset: 0,
            samples: vec![1, 2],
        },
        NarrationChunk {
            sample_offset: 4,
            samples: vec![5, 6],
        },
    ])
    .unwrap();

    let (spec, samples) = samples(&wav);
    assert_eq!(
        (spec.channels, spec.sample_rate, spec.bits_per_sample),
        (1, 16_000, 16)
    );
    assert_eq!(samples, vec![1, 2, 0, 0, 5, 6]);
}

#[test]
fn without_chunks_the_narration_is_one_second_of_silence() {
    let (_, samples) = samples(&wav(&[]).unwrap());
    assert_eq!(samples, vec![0; 16_000]);
}

#[test]
fn a_chunk_past_what_a_wav_file_holds_is_refused() {
    let chunk = NarrationChunk {
        sample_offset: u64::MAX - 1,
        samples: vec![1, 2],
    };
    assert!(wav(&[chunk]).is_err());
    let chunk = NarrationChunk {
        sample_offset: 1 << 40,
        samples: vec![1],
    };
    assert!(wav(&[chunk]).is_err());
}
