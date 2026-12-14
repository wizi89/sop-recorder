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

/** The recording file on the main window's review screen, or null once it
 *  closed; the backend then refuses its deletion. */
export async function setRecordingUnderReview(
  id: string | null,
): Promise<void> {
  return invoke("set_recording_under_review", { recordingId: id });
}

/** A recording's latest generation job. */
export type JobState = "queued" | "processing" | "completed" | "failed";

/** Where a recording stands on the recordings screen; shown through `t()`. */
export type RecordingListState = "not_sent" | "processing" | "failed" | "done";

/** One recording file, as `list_recordings` returns it. A file from a newer
 *  app (`too_new`) or one that cannot be read (`broken`) has only its id and
 *  size, and cannot be opened; it can be deleted. */
export interface RecordingEntry {
  id: string;
  title: string | null;
  started_at: string | null;
  stopped_at: string | null;
  /** Start plus the last step's time; null without steps. */
  last_step_at: string | null;
  step_count: number;
  /** The file plus a leftover journal. */
  bytes: number;
  state: RecordingListState;
  job_state: JobState | null;
  /** The latest job's server text (a failed job's error). */
  server_text: string | null;
  generated: boolean;
  /** The guide folder, only while it still exists; for `revealItemInDir`. */
  guide_folder: string | null;
  too_new: boolean;
  broken: boolean;
}

export interface RecordingList {
  recordings: RecordingEntry[];
  count: number;
  total_bytes: number;
}

/** Every recording file, newest Start first. The recordings screen and the
 *  start screen's hint poll it. */
export async function listRecordings(): Promise<RecordingList> {
  return invoke("list_recordings");
}
