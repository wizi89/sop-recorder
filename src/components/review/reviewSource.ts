import {
  deleteStep,
  listCaptureRecords,
  listSessionScreenshots,
  loadRedactions,
  loadUnrecorded,
  readScreenshotBytes,
  resetRedactions,
  saveRedactions,
  type LoadedRedactions,
  type RedactionBox,
  type StepCaptureRecord,
} from "../../lib/tauri";
import {
  deleteRecordingStep,
  recordingBoxes,
  recordingScreenshot,
  recordingSteps,
  recordingUnrecorded,
  resetRecordingBoxes,
  saveRecordingBoxes,
  type RecordingRef,
  type RecordingStep,
} from "../../lib/recordingFile";
import type { UnrecordedVisit } from "../../lib/limbos";

/** One step to show: `key` names its screenshot, `record` how it was captured. */
export interface ReviewShot {
  step: number;
  key: string;
  record?: RecordingStep;
}

/** Every read and edit of the review screen, for one recording. */
export interface ReviewSource {
  shots(): Promise<ReviewShot[]>;
  screenshot(shot: ReviewShot): Promise<Uint8Array>;
  /** The step numbers still there, after a failed delete. */
  presentSteps(): Promise<number[]>;
  unrecorded(): Promise<UnrecordedVisit[]>;
  boxes(): Promise<LoadedRedactions>;
  saveBoxes(step: number, boxes: RedactionBox[]): Promise<RedactionBox[]>;
  resetBoxes(): Promise<void>;
  deleteStep(step: number): Promise<void>;
}

/** The commands for `recording`: by id for a file, by path for a folder. */
export function reviewSource(recording: RecordingRef): ReviewSource {
  if (recording.kind === "file") {
    const { id } = recording;
    return {
      shots: async () =>
        (await recordingSteps(id)).map((record) => ({
          step: record.step,
          key: `${id}#${record.step}`,
          record,
        })),
      screenshot: (shot) => recordingScreenshot(id, shot.step),
      presentSteps: async () => (await recordingSteps(id)).map((s) => s.step),
      unrecorded: () => recordingUnrecorded(id),
      boxes: () => recordingBoxes(id),
      saveBoxes: (step, boxes) => saveRecordingBoxes(id, step, boxes),
      resetBoxes: () => resetRecordingBoxes(id),
      deleteStep: (step) => deleteRecordingStep(id, step),
    };
  }
  const dir = recording.path;
  return {
    // The records list every screenshot, so they are also the list of paths.
    // Only if they cannot be read is the folder listed on its own, and then
    // every step is marked: no record is never read as safe.
    shots: async () => {
      try {
        return (await listCaptureRecords(dir)).map(
          (record: StepCaptureRecord) => ({
            step: record.step,
            key: record.path,
            record,
          }),
        );
      } catch {
        return (await listSessionScreenshots(dir)).map((s) => ({
          step: s.step,
          key: s.path,
        }));
      }
    },
    screenshot: (shot) => readScreenshotBytes(shot.key),
    presentSteps: async () =>
      (await listSessionScreenshots(dir)).map((s) => s.step),
    unrecorded: () => loadUnrecorded(dir),
    boxes: () => loadRedactions(dir),
    saveBoxes: (step, boxes) => saveRedactions(dir, step, boxes),
    resetBoxes: () => resetRedactions(dir),
    deleteStep: (step) => deleteStep(dir, step),
  };
}

/** The same string for the same recording, to key effects on. */
export const recordingKey = (recording: RecordingRef) =>
  recording.kind === "file"
    ? `file:${recording.id}`
    : `folder:${recording.path}`;
