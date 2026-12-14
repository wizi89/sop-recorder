import type { LoadedRedactions, RedactionBox } from "../../lib/tauri";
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

/** The commands for `recording`, addressed by its id. */
export function reviewSource(recording: RecordingRef): ReviewSource {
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

/** The same string for the same recording, to key effects on. */
export const recordingKey = (recording: RecordingRef) => `file:${recording.id}`;
