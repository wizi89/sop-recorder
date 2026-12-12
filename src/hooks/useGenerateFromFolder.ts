import { useCallback } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { listSessionScreenshots } from "../lib/tauri";

/**
 * Pick an existing recording folder and run the full generation pipeline
 * against it, reusing login + the currently selected model/pipeline + upload
 * + persistence. Lets a user regenerate from a previously captured recording
 * without re-recording (e.g. retry with a different model/pipeline). The
 * folder must contain `recording.wav` and a `screenshots/` directory (a
 * recorder session dir).
 */
export function useGenerateFromFolder(
  generateFromDir: (dir: string) => Promise<void> | void,
  setError: (msg: string) => void,
  invalidFolderMessage: string,
) {
  return useCallback(async () => {
    try {
      const dir = await open({
        directory: true,
        multiple: false,
        title: "Aufnahme-Ordner wählen",
      });
      if (typeof dir === "string") {
        // Guard: make sure the picked folder is actually a recording
        // (has captured screenshots) before kicking off a real generation, so a
        // wrong folder fails fast with a friendly message instead of a cryptic
        // pipeline error after upload. list_session_screenshots returns [] when
        // there is no screenshots/ subdir.
        const shots = await listSessionScreenshots(dir);
        if (!shots || shots.length === 0) {
          setError(invalidFolderMessage);
          return;
        }
        await generateFromDir(dir);
      }
    } catch (e) {
      console.error("Generate from folder failed:", e);
      setError(invalidFolderMessage);
    }
  }, [generateFromDir, setError, invalidFolderMessage]);
}
