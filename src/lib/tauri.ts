import type { UnrecordedVisit } from "./limbos";
import { invoke } from "@tauri-apps/api/core";
import { emitTo } from "@tauri-apps/api/event";
import type { Phase } from "./errorPhase";

export interface SessionState {
  logged_in: boolean;
  email: string | null;
}

/** How the recorder handles error reports. `ask` shows the dialog for every
 *  report, `always` sends without one, `never` collects nothing at all. */
export type ErrorReportMode = "ask" | "always" | "never";

export interface AppSettings {
  output_dir: string;
  logs_dir: string;
  hide_from_screenshots: boolean;
  upload_target: string | null;
  skip_pii_check: boolean;
  pipeline_version: number;
  generation_model: string;
  error_reports: ErrorReportMode;
  /** Opt in to the beta channel instead of stable releases. */
  beta_updates: boolean;
  /** What a step captures; read once at recording start. */
  capture_mode: "active_window" | "monitor";
  /** Password fields filled before a screenshot is written (Windows only). */
  mask_passwords: boolean;
}

export async function login(
  email: string,
  password: string,
): Promise<SessionState> {
  return invoke("login", { email, password });
}

/**
 * Open the web app's login in the user's real browser and wait for the
 * callback. Resolves when the recorder has a session, rejects with a message
 * key or text on every other ending (cancel, timeout, verification failure,
 * a server without the endpoint).
 */
export async function loginViaBrowser(): Promise<SessionState> {
  return invoke("login_via_browser");
}

export async function cancelBrowserLogin(): Promise<void> {
  return invoke("cancel_browser_login");
}

export async function logout(): Promise<void> {
  return invoke("logout");
}

export async function refreshSession(): Promise<SessionState> {
  return invoke("refresh_session");
}

export async function getSessionState(): Promise<SessionState> {
  return invoke("get_session_state");
}

export async function getSettings(): Promise<AppSettings> {
  return invoke("get_settings");
}

export async function saveSettings(settings: AppSettings): Promise<void> {
  return invoke("save_settings", { settings });
}

export async function startRecording(): Promise<void> {
  return invoke("start_recording");
}

/// What a stopped recording left behind. `failed_captures` is non-zero when a
/// screenshot could not be taken or written: the recording is short of what the
/// user did, and the review screen says so.
export interface StoppedRecording {
  output_dir: string;
  failed_captures: number;
  /** Set when the recording went to its recording file (a hidden setting):
   * there is no folder to review, and `output_dir` was never created. */
  recording_id?: string | null;
}

export async function stopRecording(): Promise<StoppedRecording> {
  return invoke("stop_recording");
}

/**
 * Delete the most recently captured screenshot from the active recording
 * session. Returns the new screenshot count after deletion.
 * Throws if no session is active, counter is already 0, or a capture is
 * currently in-flight.
 */
export async function deleteLastScreenshot(): Promise<number> {
  return invoke("delete_last_screenshot");
}

/** A recording that was stopped but never generated. */
export interface UnfinishedRecording {
  output_dir: string;
  guide_title: string;
}

/** The newest unfinished recording from the last week, if any. */
export async function unfinishedRecording(): Promise<UnfinishedRecording | null> {
  return invoke("unfinished_recording");
}

/**
 * Follow again the handed-off jobs the app was following when it closed, and
 * save what the finished ones ended in. Once per start; needs a sign-in.
 */
export async function catchUpJobs(): Promise<void> {
  return invoke("catch_up_jobs");
}

/**
 * Ask the main window to open recording `id` on its review screen: "Öffnen"
 * and "Erneut senden" on the recordings screen. The main window opens it, or
 * refuses while it records, reviews or sends and says why with
 * `OPEN_REFUSED_EVENT`.
 *
 * TODO(#197): the main window's listener for this event comes with #197;
 * until then nothing answers it.
 */
export async function openRecordingOnReview(id: string): Promise<void> {
  await emitTo("main", "recordings:open", { id });
}

/** The main window's answer when it will not open a recording. */
export const OPEN_REFUSED_EVENT = "recordings:open_refused";
export interface OpenRefused {
  id: string;
  reason: string;
}

/** Stop offering a recording at startup. Its files stay on disk. */
export async function discardRecording(outputDir: string): Promise<void> {
  return invoke("discard_recording", { outputDir });
}

/** One screenshot: the step number from its file name, and its path. */
export interface SessionScreenshot {
  step: number;
  path: string;
}

/**
 * Every screenshot in a recording folder, in step order. The step number comes
 * from the file name, so gaps (failed captures, deleted steps) keep the other
 * steps' numbers.
 */
export async function listSessionScreenshots(
  outputDir: string,
): Promise<SessionScreenshot[]> {
  return invoke("list_session_screenshots", { outputDir });
}

export interface StepCaptureRecord {
  step: number;
  path: string;
  capture_scope: "window" | "monitor" | "monitor_fallback" | "unknown";
  password_check: "ok" | "flagged" | "off" | "unknown";
  /** The window list behind the step was partial; marks it with masking on or off. */
  window_list_partial: boolean;
  /** Seconds into the recording the step was taken; places the limbos. */
  timestamp_seconds: number;
}

/** How each screenshot was captured; a missing sidecar reads as `unknown`. */
export async function listCaptureRecords(
  outputDir: string,
): Promise<StepCaptureRecord[]> {
  return invoke("list_capture_records", { outputDir });
}

/** The recording's visits to unrecorded windows; empty when there were none. */
export async function loadUnrecorded(
  outputDir: string,
): Promise<UnrecordedVisit[]> {
  return invoke("load_unrecorded", { outputDir });
}

/** `[x, y, width, height]` in saved-image pixels. */
export type RedactionBox = [number, number, number, number];

/** The review screen's boxes for a recording (review-redaction D5). */
export interface LoadedRedactions {
  /** Boxes per step number; keys are the numbers as strings. */
  steps: Record<string, RedactionBox[]>;
  /** Steps a delete left part way; the upload refuses until they are deleted again. */
  leftover_steps: number[];
  /** Set when the stored boxes cannot be read; only a reset clears it. */
  unreadable: string | null;
}

export async function loadRedactions(
  outputDir: string,
): Promise<LoadedRedactions> {
  return invoke("load_redactions", { outputDir });
}

/** Replace one step's boxes; resolves to what is now stored for it. */
export async function saveRedactions(
  outputDir: string,
  step: number,
  boxes: RedactionBox[],
): Promise<RedactionBox[]> {
  return invoke("save_redactions", { outputDir, step, boxes });
}

/** Delete the recording's stored boxes, readable or not. */
export async function resetRedactions(outputDir: string): Promise<void> {
  return invoke("reset_redactions", { outputDir });
}

/** Remove a step's screenshot, metadata and boxes. Idempotent. */
export async function deleteStep(
  outputDir: string,
  step: number,
): Promise<void> {
  return invoke("delete_step", { outputDir, step });
}

/** Prefix of an upload refused because of the boxes (see `generate.rs`). */
export const REDACTION_REFUSAL = "[redaction] ";

/**
 * Read a screenshot file as raw bytes. The frontend wraps the result in a
 * Blob and creates an object URL for display -- this sidesteps the need to
 * configure Tauri's asset protocol to allow arbitrary filesystem paths.
 */
export async function readScreenshotBytes(path: string): Promise<Uint8Array> {
  const bytes = await invoke<number[]>("read_screenshot_bytes", { path });
  return new Uint8Array(bytes);
}

/**
 * `undetermined` means the OS has never asked. It is worth keeping apart from
 * `denied`, because only `undetermined` can be resolved by prompting: macOS
 * shows the dialog once and, after a refusal, the request call does nothing at
 * all. A screen that treats the two alike offers a button that cannot work.
 */
export type MicPermissionState =
  | "granted"
  | "denied"
  | "undetermined"
  | "unknown";
/**
 * No `undetermined` here: `CGPreflightScreenCaptureAccess` answers yes or no
 * and macOS exposes nothing finer, so a refusal is indistinguishable from a
 * question never asked. Both are handled the same way -- send the user to
 * System Settings, which is where this grant is made either way.
 */
export type ScreenRecordingPermissionState = "granted" | "denied" | "unknown";
/**
 * Whether the global input hook can be installed. macOS only: without the
 * Accessibility grant the recorder runs and captures no steps at all.
 */
export type AccessibilityPermissionState = "granted" | "denied" | "unknown";

function normalizePermission<
  T extends "granted" | "denied" | "undetermined" | "unknown",
>(state: string): T {
  if (state === "granted" || state === "denied" || state === "undetermined") {
    return state as T;
  }
  return "unknown" as T;
}

export async function getMicrophonePermissionState(): Promise<MicPermissionState> {
  try {
    return normalizePermission<MicPermissionState>(
      await invoke<string>("get_microphone_permission_state"),
    );
  } catch {
    return "unknown";
  }
}

export async function getScreenRecordingPermissionState(): Promise<ScreenRecordingPermissionState> {
  try {
    return normalizePermission<ScreenRecordingPermissionState>(
      await invoke<string>("get_screen_recording_permission_state"),
    );
  } catch {
    return "unknown";
  }
}

export async function getAccessibilityPermissionState(): Promise<AccessibilityPermissionState> {
  try {
    return normalizePermission<AccessibilityPermissionState>(
      await invoke<string>("get_accessibility_permission_state"),
    );
  } catch {
    return "unknown";
  }
}

/**
 * Relaunch the app so newly granted macOS permissions take effect.
 * Screen Recording and Accessibility apply only to a fresh process.
 */
export async function restartApp(): Promise<void> {
  return invoke("restart_app");
}

/** `handed_off`: the server queued the job (`Prefer: respond-async`); the
 *  app follows it in the background and is ready for the next recording. */
export type GenerationOutcome = "done" | "handed_off";

/** Generate from the recording folder `outputDir`, or from the recording
 *  file `recordingId` when it is set. */
export async function runGeneration(
  outputDir: string | null,
  recordingId: string | null = null,
): Promise<GenerationOutcome> {
  return invoke("run_generation", { outputDir, recordingId });
}

export interface OrgFeatures {
  advanced_settings: boolean;
}

export interface Quota {
  count: number;
  limit: number;
  remaining: number;
  features: OrgFeatures;
  generation_settings?: GenerationSettings;
}

export interface GenerationSettings {
  pipeline_versions: number[];
  models: string[];
  default_model: string;
}

export async function getQuota(): Promise<Quota> {
  return invoke("get_quota");
}

export async function getWebappUrl(): Promise<string> {
  return invoke("get_webapp_url");
}

/** One term of the org glossary ("Wörterbuch"). */
export interface GlossaryTerm {
  id: string;
  term: string;
}

/** The org glossary, sorted by the server; `can_edit`: the caller may change
 *  it in the web app (the recorder only reads). */
export interface OrgGlossary {
  terms: GlossaryTerm[];
  can_edit: boolean;
}

/**
 * Fetch the org glossary. Resolves `null` when the server does not offer it
 * (an older server answers 404); rejects on every other failure.
 */
export async function getOrgGlossary(): Promise<OrgGlossary | null> {
  return invoke("get_org_glossary");
}

/**
 * One selectable generation pipeline. `display_name` and `description` are
 * user-facing copy authored on the server; `id` is the only value ever sent
 * back with an upload.
 */
export interface Pipeline {
  id: string;
  display_name: string;
  description: string;
}

/**
 * Fetch the pipeline catalogue. Never rejects on a server or network failure:
 * the command falls back to the last good catalogue, or an empty list. An
 * empty list means "no selector", not "something went wrong".
 */
export async function getPipelines(): Promise<Pipeline[]> {
  return invoke("get_pipelines");
}

/** Read the remembered pipeline choice. Empty string means none. */
export async function getSelectedPipeline(): Promise<string> {
  return invoke("get_selected_pipeline");
}

/** Remember a pipeline choice for next time. Empty string clears it. */
export async function setSelectedPipeline(pipelineId: string): Promise<void> {
  return invoke("set_selected_pipeline", { pipelineId });
}

/**
 * Show the compact recording bar in the corner of the work area, and tell the
 * capture side where it landed, so a click on Stop is not captured as a step.
 * Rejects only when the bar's window is missing.
 */
export async function showRecordingBar(): Promise<void> {
  return invoke("show_recording_bar");
}

/** Hide the recording bar and stop excluding its region from capture. */
export async function hideRecordingBar(): Promise<void> {
  return invoke("hide_recording_bar");
}

/**
 * Open the System Settings pane for a refused permission.
 *
 * Goes through a command rather than the opener plugin: that plugin's default
 * scope is `http`, `https`, `mailto` and `tel`, so the
 * `x-apple.systempreferences:` URL was rejected before reaching the OS and the
 * link silently did nothing. The Rust side matches `pane` against a fixed
 * allowlist.
 */
export async function openPrivacySettings(
  pane: "microphone" | "screen" | "accessibility",
): Promise<void> {
  return invoke("open_privacy_settings", { pane });
}

export type PermissionName = "microphone" | "screen" | "accessibility";

/**
 * Raise the OS prompt for one permission and return where it stands after.
 *
 * Per permission rather than all at once, because macOS shows a dialog only
 * while a permission is undetermined. A single "grant everything" button could
 * not keep that promise once one had been refused: it did nothing for that one
 * and gave no hint why.
 */
export async function requestPermission(
  which: PermissionName,
): Promise<string> {
  return invoke<string>("request_permission", { which });
}

// -- Error reports --

/** What a report may contain. Mirrors `ErrorReport` in `error_reports.rs`;
 *  the fields it lacks are the guarantee -- there is no screenshot, audio,
 *  transcript, guide, email, token or output path field anywhere in it. */
export interface ErrorReport {
  schema_version: number;
  report_id: string;
  kind: "panic" | "command_error" | "ui_error";
  occurred_at: string;
  app_version: string;
  os: string;
  os_version: string;
  arch: string;
  locale: string;
  phase: string;
  message: string;
  location: string | null;
  log_tail: string[];
  settings: {
    upload_target: string | null;
    pipeline_version: number;
    generation_model: string;
    hide_from_screenshots: boolean;
    skip_pii_check: boolean;
  } | null;
  job_id: string | null;
  comment: string | null;
  consent: "pending" | "granted";
}

export interface SubmittedReport {
  report_id: string;
  number: string;
}

/** The event the Rust side emits when a report appears, carrying its id. A
 *  panic on a thread other than the main one leaves the process running, so
 *  the dialog should not wait for a relaunch that may never come. */
export const ERROR_REPORT_CREATED = "error_report:created";

/** Every report still waiting on disk, oldest first. Empty when reports are
 *  switched off. */
export async function listErrorReports(): Promise<ErrorReport[]> {
  return invoke("list_error_reports");
}

export async function readErrorReport(
  reportId: string,
): Promise<ErrorReport | null> {
  return invoke("read_error_report", { reportId });
}

/** Create a report for a failure the webview saw. Answers null when reports
 *  are switched off, which is not an error. */
export async function createErrorReport(
  kind: "command_error" | "ui_error",
  phase: string,
  message: string,
  jobId?: string | null,
): Promise<ErrorReport | null> {
  return invoke("create_error_report", {
    kind,
    phase,
    message,
    jobId: jobId ?? null,
  });
}

/** Record the user's answer. Declining deletes the file; nothing has been
 *  transmitted at that point, and nothing will be. */
export async function decideErrorReport(
  reportId: string,
  grant: boolean,
  comment?: string | null,
): Promise<ErrorReport | null> {
  return invoke("decide_error_report", {
    reportId,
    grant,
    comment: comment ?? null,
  });
}

/** The absolute path of a report's file, for revealing it in the file
 *  manager. The webview cannot build this itself -- the reports directory is
 *  resolved on the Rust side and differs per platform. */
export async function errorReportPath(reportId: string): Promise<string> {
  return invoke("error_report_path", { reportId });
}

/** Send every granted report the current session can carry. A report created
 *  while signed out waits for this to run after the next sign-in. */
export async function submitErrorReports(): Promise<SubmittedReport[]> {
  return invoke("submit_error_reports");
}

/** Whether the installation has switched error reports off. */
export async function areErrorReportsForcedOff(): Promise<boolean> {
  try {
    return await invoke<boolean>("are_error_reports_forced_off");
  } catch {
    return false;
  }
}

/**
 * Force a failure on purpose, for testing the report flow by hand.
 *
 * Dev builds only: the Rust side gates its bodies on `debug_assertions` and
 * answers with a refusal in a release binary. Only reachable from the dev-only
 * buttons on the settings page.
 */
export async function debugTriggerFailure(kind: string): Promise<void> {
  await invoke("debug_trigger_failure", { kind });
}

/**
 * The phase last published to the Rust side.
 *
 * Mirrored here because the two global error handlers in `main.tsx` and the
 * React error boundary are synchronous and outside the component tree, so they
 * cannot read React state or await a command. They used to pass the literal
 * `"unknown"`, which is why every webview error arrived with no idea what the
 * user was doing.
 */
let currentPhase: Phase = "unknown";

/** What the webview last told the Rust side the user was doing. */
export function errorReportPhase(): Phase {
  return currentPhase;
}

/**
 * Publish the current screen as the report phase.
 *
 * Idempotent and cheap: repeats are dropped, so callers can fire it from an
 * effect on every render without thinking about it.
 */
export async function setErrorReportPhase(
  phase: Phase,
  force = false,
): Promise<void> {
  // Each webview is its own JS context with its own mirror, but they share one
  // phase in Rust. So when the settings window sets `settings` and closes, the
  // main window's mirror still says what it said before and the dedup would
  // skip the restore. `force` is how the main window reclaims the phase on
  // regaining focus.
  if (phase === currentPhase && !force) return;
  currentPhase = phase;
  try {
    await invoke("set_error_report_phase", { phase });
  } catch (e) {
    // A phase that did not land is a mislabelled report, never a lost one.
    console.warn("Phase für Fehlerberichte konnte nicht gesetzt werden:", e);
  }
}
