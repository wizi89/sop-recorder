import { useEffect, useState } from "react";
import { useTranslation } from "../hooks/useTranslation";
import { listJobs, type JobEntry } from "../lib/tauri";

/** How often the list asks the backend again while it is shown. */
const REFRESH_MS = 5_000;

const STATE_KEY = {
  queued: "jobs.processing",
  processing: "jobs.processing",
  completed: "jobs.completed",
  failed: "jobs.failed",
} as const;

/**
 * The handed-off generation jobs ("In Bearbeitung"), each by its guide title
 * and state. A failed job shows the server's text as is, never parsed, and
 * can be sent again. Renders nothing when there are no jobs.
 */
export function JobList({ onResend }: { onResend: (dir: string) => void }) {
  const { t } = useTranslation();
  const [jobs, setJobs] = useState<JobEntry[]>([]);

  useEffect(() => {
    let alive = true;
    const refresh = () =>
      listJobs()
        .then((list) => {
          if (alive) setJobs(list ?? []);
        })
        .catch((e) => console.warn("list_jobs failed:", e));
    void refresh();
    const id = setInterval(() => void refresh(), REFRESH_MS);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, []);

  if (jobs.length === 0) return null;

  return (
    <div className="w-56 text-left" style={{ fontSize: "0.75rem" }}>
      <div className="mb-1" style={{ color: "#6B7780" }}>
        {t("jobs.title")}
      </div>
      <ul className="flex flex-col gap-1.5">
        {jobs.map((job) => (
          <li key={`${job.output_dir}/${job.job_id}`}>
            <div className="flex justify-between gap-2">
              <span className="truncate" title={job.guide_title}>
                {job.guide_title}
              </span>
              <span
                className={`shrink-0 ${job.state === "failed" ? "text-error" : ""}`}
                style={
                  job.state === "failed" ? undefined : { color: "#6B7780" }
                }
              >
                {t(STATE_KEY[job.state])}
              </span>
            </div>
            {job.state === "failed" && (
              <>
                {job.error && (
                  <div style={{ color: "#6B7780" }}>{job.error}</div>
                )}
                <button
                  onClick={() => onResend(job.output_dir)}
                  className="btn-secondary mt-1 px-2 py-1 text-xs"
                >
                  {t("jobs.resend")}
                </button>
              </>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
}
