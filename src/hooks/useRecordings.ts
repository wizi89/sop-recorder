import { useCallback, useEffect, useState } from "react";
import { listRecordings, type RecordingList } from "../lib/recordingFile";

/** How often the list is read again while it is shown: a job finishing or a
 *  recording deleted elsewhere shows within this time. */
export const REFRESH_MS = 5_000;

/**
 * The recordings on this machine, read now and every `REFRESH_MS` while
 * `active`. `list` stays null until the first read; a later failed read keeps
 * the last list and only sets `failed`. `reload` reads again at once.
 */
export function useRecordings(active = true) {
  const [list, setList] = useState<RecordingList | null>(null);
  const [failed, setFailed] = useState(false);
  const [tick, setTick] = useState(0);

  useEffect(() => {
    if (!active) return;
    // `tick` only restarts the effect, so `reload` reads at once.
    void tick;
    let alive = true;
    const read = () =>
      listRecordings()
        .then((l) => {
          if (!alive) return;
          setList(l);
          setFailed(false);
        })
        .catch((e) => {
          console.warn("list_recordings failed:", e);
          if (alive) setFailed(true);
        });
    void read();
    const id = setInterval(() => void read(), REFRESH_MS);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, [active, tick]);

  const reload = useCallback(() => setTick((t) => t + 1), []);
  return { list, failed, reload };
}
