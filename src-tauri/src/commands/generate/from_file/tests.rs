use super::*;
use crate::capture::screenshot::MarkerBox;
use crate::output::step_meta::{CaptureScope, PasswordCheck, StepMeta};
use crate::store::{fixture, Msg, Step};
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

const BLACK: image::Rgba<u8> = image::Rgba([0, 0, 0, 255]);

fn decoded(bytes: &[u8]) -> image::RgbaImage {
    image::load_from_memory(bytes).unwrap().to_rgba8()
}

/// A recording with steps 1 and 3 (step 2 deleted), a box on step 3 and one
/// second of narration.
#[test]
fn a_recording_file_sends_its_title_narration_steps_and_screenshots() {
    let data = tempdir().unwrap();
    let writer = fixture::started(data.path());
    for n in [1, 2, 3] {
        writer
            .write(Msg::Step(Step {
                meta: meta(n),
                screenshot: png(10, 10),
            }))
            .unwrap();
    }
    writer.write(Msg::DeleteStep(2)).unwrap();
    writer
        .write(Msg::Boxes {
            step: 3,
            boxes: vec![[2, 2, 3, 3]],
        })
        .unwrap();
    writer
        .write(Msg::Narration(NarrationChunk {
            sample_offset: 0,
            samples: vec![0; 16_000],
        }))
        .unwrap();
    drop(writer);

    let sent = inputs(data.path(), fixture::ID).unwrap();

    let recording =
        crate::store::read::recording(&crate::store::open(data.path(), fixture::ID).unwrap())
            .unwrap()
            .unwrap();
    assert_eq!(sent.title, recording.title);
    assert_eq!(sent.audio, wav(&[]).unwrap());
    assert_eq!(sent.steps, Some(vec![meta(1), meta(3)]));
    assert_eq!(
        sent.screenshots.iter().map(|s| s.order).collect::<Vec<_>>(),
        vec![1, 3]
    );
    assert_eq!(sent.screenshots[0].bytes, png(10, 10));
    let boxed = decoded(&sent.screenshots[1].bytes);
    assert_eq!(*boxed.get_pixel(2, 2), BLACK);
    assert_eq!(*boxed.get_pixel(0, 0), image::Rgba([200, 210, 220, 255]));
}

#[test]
fn a_box_partly_outside_is_clipped_and_the_upload_proceeds() {
    let data = tempdir().unwrap();
    let writer = fixture::started(data.path());
    writer
        .write(Msg::Step(Step {
            meta: meta(1),
            screenshot: png(4, 4),
        }))
        .unwrap();
    writer
        .write(Msg::Boxes {
            step: 1,
            boxes: vec![[2, 2, 50, 50]],
        })
        .unwrap();
    drop(writer);

    let sent = inputs(data.path(), fixture::ID).unwrap();

    let img = decoded(&sent.screenshots[0].bytes);
    assert_eq!(img.pixels().filter(|p| **p == BLACK).count(), 4);
}

#[test]
fn boxes_on_a_recording_with_a_gap_land_on_the_right_step() {
    let data = tempdir().unwrap();
    let writer = fixture::started(data.path());
    for n in [1, 3, 4] {
        writer
            .write(Msg::Step(Step {
                meta: meta(n),
                screenshot: png(4, 4),
            }))
            .unwrap();
    }
    writer
        .write(Msg::Boxes {
            step: 3,
            boxes: vec![[0, 0, 4, 4]],
        })
        .unwrap();
    drop(writer);

    let sent = inputs(data.path(), fixture::ID).unwrap();

    assert_eq!(
        sent.screenshots.iter().map(|s| s.order).collect::<Vec<_>>(),
        vec![1, 3, 4]
    );
    let black = |i: usize| {
        decoded(&sent.screenshots[i].bytes)
            .pixels()
            .all(|p| *p == BLACK)
    };
    assert!(!black(0) && black(1) && !black(2));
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
