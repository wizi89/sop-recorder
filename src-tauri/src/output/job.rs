//! A recording's generation job, kept as `job.json` in the recording's folder
//! once the upload was handed off (`Prefer: respond-async`). The job id lives
//! with the recording, so neither an app restart nor a second recording loses
//! it.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const FILE: &str = "job.json";

/// Where a handed-off job stands, as far as the app knows.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Processing,
    Completed,
    Failed,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub job_id: String,
    pub guide_title: String,
    /// ISO 8601, when the upload was handed off.
    pub created_at: String,
    pub state: JobState,
    /// The server's `error` text of a failed job, kept as is and never parsed.
    /// Not shown to the user yet: the "In Bearbeitung" list (#157) will.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Write `job.json`, replacing the previous one in a single rename so a crash
/// never leaves half a file.
pub fn write_job(dir: &Path, job: &Job) -> std::io::Result<()> {
    let tmp = dir.join("job.json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(job)?)?;
    fs::rename(&tmp, dir.join(FILE))
}

/// Every readable `job.json` one folder below `base` whose job was handed
/// off within `max_age` of `now`, newest first. Older jobs are left out: the
/// same week the unfinished-recording offer looks back.
pub fn list_jobs(base: &Path, now: SystemTime, max_age: Duration) -> Vec<(PathBuf, Job)> {
    let Ok(entries) = fs::read_dir(base) else {
        return Vec::new();
    };
    let created = |job: &Job| -> Option<SystemTime> {
        chrono::DateTime::parse_from_rfc3339(&job.created_at)
            .ok()
            .map(Into::into)
    };
    let mut jobs: Vec<(PathBuf, Job, SystemTime)> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter_map(|p| read_job(&p).map(|job| (p, job)))
        .filter_map(|(p, job)| created(&job).map(|t| (p, job, t)))
        .filter(|(_, _, t)| now.duration_since(*t).map_or(true, |age| age <= max_age))
        .collect();
    jobs.sort_by_key(|j| std::cmp::Reverse(j.2));
    jobs.into_iter().map(|(p, job, _)| (p, job)).collect()
}

pub fn read_job(dir: &Path) -> Option<Job> {
    serde_json::from_str(&fs::read_to_string(dir.join(FILE)).ok()?).ok()
}

/// The folder has a job the server still runs or has finished, so uploading
/// the recording again would make a second guide. Only a failed job may be
/// sent again. A `job.json` that cannot be read still names a job: it counts.
pub fn has_live_job(dir: &Path) -> bool {
    dir.join(FILE).exists() && read_job(dir).is_none_or(|job| job.state != JobState::Failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn job(state: JobState) -> Job {
        Job {
            job_id: "job-1".into(),
            guide_title: "Rechnung buchen".into(),
            created_at: "2026-12-12T10:00:00Z".into(),
            state,
            error: None,
        }
    }

    #[test]
    fn a_written_job_reads_back() {
        let dir = tempdir().unwrap();
        let mut failed = job(JobState::Failed);
        failed.error = Some("Personenbezogene Daten erkannt.".into());
        write_job(dir.path(), &failed).unwrap();
        assert_eq!(read_job(dir.path()), Some(failed));
        assert!(!dir.path().join("job.json.tmp").exists());
    }

    #[test]
    fn the_state_is_stored_in_snake_case() {
        let dir = tempdir().unwrap();
        write_job(dir.path(), &job(JobState::Processing)).unwrap();
        let raw = fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(raw.contains(r#""state": "processing""#), "{raw}");
        assert!(!raw.contains("error"), "{raw}");
    }

    #[test]
    fn only_a_failed_job_may_be_sent_again() {
        let dir = tempdir().unwrap();
        assert!(!has_live_job(dir.path()), "no job.json, no job");
        for (state, live) in [
            (JobState::Queued, true),
            (JobState::Processing, true),
            (JobState::Completed, true),
            (JobState::Failed, false),
        ] {
            write_job(dir.path(), &job(state)).unwrap();
            assert_eq!(has_live_job(dir.path()), live, "{state:?}");
        }
    }

    const WEEK: Duration = Duration::from_secs(7 * 24 * 3600);

    fn at(rfc3339: &str) -> SystemTime {
        chrono::DateTime::parse_from_rfc3339(rfc3339)
            .unwrap()
            .into()
    }

    /// A recording folder `name` under `base` with a job handed off at `created_at`.
    fn handed_off(base: &Path, name: &str, created_at: &str) {
        let dir = base.join(name);
        fs::create_dir_all(&dir).unwrap();
        let mut job = job(JobState::Processing);
        job.job_id = name.into();
        job.created_at = created_at.into();
        write_job(&dir, &job).unwrap();
    }

    #[test]
    fn list_jobs_returns_the_last_weeks_jobs_newest_first() {
        let base = tempdir().unwrap();
        handed_off(base.path(), "a", "2026-12-10T09:00:00Z");
        handed_off(base.path(), "b", "2026-12-12T09:00:00Z");
        handed_off(base.path(), "old", "2026-12-01T09:00:00Z");
        fs::create_dir_all(base.path().join("no-job")).unwrap();
        fs::create_dir_all(base.path().join("broken")).unwrap();
        fs::write(base.path().join("broken").join(FILE), "{not json").unwrap();

        let jobs = list_jobs(base.path(), at("2026-12-12T12:00:00Z"), WEEK);

        let ids: Vec<_> = jobs.iter().map(|(_, j)| j.job_id.as_str()).collect();
        assert_eq!(ids, vec!["b", "a"]);
        assert_eq!(jobs[0].0, base.path().join("b"));
    }

    #[test]
    fn list_jobs_of_a_missing_output_dir_is_empty() {
        let base = tempdir().unwrap();
        let missing = base.path().join("nope");
        assert!(list_jobs(&missing, at("2026-12-12T12:00:00Z"), WEEK).is_empty());
    }

    #[test]
    fn an_unreadable_job_file_still_counts_as_a_job() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join(FILE), "{not json").unwrap();
        assert!(has_live_job(dir.path()));
    }
}
