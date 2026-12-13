import { invoke } from "@tauri-apps/api/core";
import type { UnrecordedVisit } from "./limbos";
import type {
  LoadedRedactions,
  RedactionBox,
  StepCaptureRecord,
} from "./tauri";

/**
 * What the review screen opens: a recording file by its id (ADR-0007), or a
 * recording folder by its path until the switch-on ticket.
 */
export type RecordingRef =
  | { kind: "file"; id: string }
  | { kind: "folder"; path: string };

/** A step of a recording file, as the review screen marks it. */
export type RecordingStep = Omit<StepCaptureRecord, "path">;

export async function recordingSteps(id: string): Promise<RecordingStep[]> {
  return invoke("recording_steps", { recordingId: id });
}

export async function recordingScreenshot(
  id: string,
  step: number,
): Promise<Uint8Array> {
  const bytes = await invoke<number[]>("recording_screenshot", {
    recordingId: id,
    step,
  });
  return new Uint8Array(bytes);
}

export async function recordingUnrecorded(
  id: string,
): Promise<UnrecordedVisit[]> {
  return invoke("recording_unrecorded", { recordingId: id });
}

export async function recordingBoxes(id: string): Promise<LoadedRedactions> {
  return invoke("recording_boxes", { recordingId: id });
}

/** Replace one step's boxes; resolves to what is now stored for it. */
export async function saveRecordingBoxes(
  id: string,
  step: number,
  boxes: RedactionBox[],
): Promise<RedactionBox[]> {
  return invoke("save_recording_boxes", { recordingId: id, step, boxes });
}

export async function resetRecordingBoxes(id: string): Promise<void> {
  return invoke("reset_recording_boxes", { recordingId: id });
}

/** The step's screenshot and boxes go in one transaction. */
export async function deleteRecordingStep(
  id: string,
  step: number,
): Promise<void> {
  return invoke("delete_recording_step", { recordingId: id, step });
}

/** "Verwerfen": the recording file is deleted for good. */
export async function deleteRecording(id: string): Promise<void> {
  return invoke("delete_recording", { recordingId: id });
}
