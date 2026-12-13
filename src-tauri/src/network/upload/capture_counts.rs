//! The per-value counts of how an upload's screenshots were protected.

use std::path::Path;

use super::UploadScreenshot;
use crate::output::step_meta::{self, CaptureScope, PasswordCheck, StepMeta};

/// How the uploaded screenshots were protected, counted per value
/// (privacy-capture D9), and how many came from a partial window list. Taken
/// from the sidecars next to the PNGs, never from settings, so a regenerated or legacy folder reports what its files say; a
/// screenshot without a sidecar counts as `unknown`.
///
/// `steps` are those sidecars, already read by the caller, when they pair one
/// to one with the screenshots; only when they do not is the folder read
/// again, to count the screenshots that have one.
pub(super) fn capture_counts(
    screenshots: &[UploadScreenshot],
    steps: Option<&[StepMeta]>,
) -> (serde_json::Value, serde_json::Value, usize) {
    let mut scopes = serde_json::Map::new();
    for scope in [
        CaptureScope::Window,
        CaptureScope::Monitor,
        CaptureScope::MonitorFallback,
        CaptureScope::Unknown,
    ] {
        scopes.insert(scope.as_str().into(), 0.into());
    }
    let mut checks = serde_json::Map::new();
    for check in [
        PasswordCheck::Ok,
        PasswordCheck::Flagged,
        PasswordCheck::Off,
        PasswordCheck::Unknown,
    ] {
        checks.insert(check.as_str().into(), 0.into());
    }
    let records: Vec<StepMeta> = match steps {
        Some(steps) if steps.len() == screenshots.len() => steps.to_vec(),
        _ => {
            // Every screenshot of an upload lives in one `screenshots` folder.
            let dir = screenshots
                .first()
                .and_then(|shot| shot.path.as_deref()?.parent())
                .unwrap_or(Path::new("."));
            let orders: Vec<u32> = screenshots.iter().map(|shot| shot.order).collect();
            step_meta::capture_records(dir, &orders)
        }
    };
    for meta in &records {
        for (map, key) in [
            (&mut scopes, meta.capture_scope.as_str()),
            (&mut checks, meta.password_check.as_str()),
        ] {
            let count = map[key].as_u64().unwrap_or(0) + 1;
            map.insert(key.into(), count.into());
        }
    }
    let partial = records.iter().filter(|m| m.window_list_partial).count();
    (scopes.into(), checks.into(), partial)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::step_meta::write_sidecar;
    use std::path::PathBuf;
    use tempfile::tempdir;

    fn recording(
        dir: &Path,
        steps: &[(u32, Option<(CaptureScope, PasswordCheck)>)],
    ) -> Vec<(u32, PathBuf)> {
        steps
            .iter()
            .map(|(order, record)| {
                let png = dir.join(format!("step_{:02}.png", order));
                std::fs::write(&png, b"png").unwrap();
                if let Some((capture_scope, password_check)) = record {
                    write_sidecar(
                        dir,
                        &StepMeta {
                            order: *order,
                            capture_scope: *capture_scope,
                            password_check: *password_check,
                            ..Default::default()
                        },
                    )
                    .unwrap();
                }
                (*order, png)
            })
            .collect()
    }

    fn shots(paths: &[(u32, PathBuf)]) -> Vec<UploadScreenshot> {
        paths
            .iter()
            .map(|(order, path)| UploadScreenshot {
                order: *order,
                path: Some(path.clone()),
                bytes: Vec::new(),
            })
            .collect()
    }

    fn counts(paths: &[(u32, PathBuf)]) -> (serde_json::Value, serde_json::Value, usize) {
        capture_counts(&shots(paths), None)
    }

    /// The spec's "default settings" scenario: five window steps, one flagged.
    #[test]
    fn a_normal_recording_is_counted_from_its_sidecars() {
        let dir = tempdir().unwrap();
        let mut steps: Vec<_> = (1..=4)
            .map(|n| (n, Some((CaptureScope::Window, PasswordCheck::Ok))))
            .collect();
        steps.push((5, Some((CaptureScope::Window, PasswordCheck::Flagged))));
        let (scopes, checks, _) = counts(&recording(dir.path(), &steps));
        assert_eq!(scopes["window"], 5);
        assert_eq!(scopes["unknown"], 0);
        assert_eq!(checks["ok"], 4);
        assert_eq!(checks["flagged"], 1);
    }

    /// Counted apart from the password checks, with masking off too (#57).
    #[test]
    fn steps_from_a_partial_window_list_are_counted() {
        let dir = tempdir().unwrap();
        for (order, partial) in [(1, true), (2, false), (3, true)] {
            write_sidecar(
                dir.path(),
                &StepMeta {
                    order,
                    capture_scope: CaptureScope::Monitor,
                    password_check: PasswordCheck::Off,
                    window_list_partial: partial,
                    ..Default::default()
                },
            )
            .unwrap();
            std::fs::write(dir.path().join(format!("step_{order:02}.png")), b"png").unwrap();
        }
        let paths: Vec<_> = (1..=3)
            .map(|n| (n, dir.path().join(format!("step_{n:02}.png"))))
            .collect();
        let (_, checks, partial) = counts(&paths);
        assert_eq!(partial, 2);
        assert_eq!(checks["off"], 3);
        assert_eq!(checks["flagged"], 0);
    }

    #[test]
    fn regenerating_a_folder_reports_the_same_counts() {
        let dir = tempdir().unwrap();
        let paths = recording(
            dir.path(),
            &[
                (1, Some((CaptureScope::Monitor, PasswordCheck::Off))),
                (2, Some((CaptureScope::MonitorFallback, PasswordCheck::Ok))),
            ],
        );
        assert_eq!(counts(&paths), counts(&paths));
        assert_eq!(counts(&paths).0["monitor_fallback"], 1);
    }

    /// The upload counts from the sidecars it already read for
    /// `metadata.steps`, and gets what reading the folder again would give.
    #[test]
    fn counting_from_the_steps_already_read_matches_the_folder() {
        let dir = tempdir().unwrap();
        let paths = recording(
            dir.path(),
            &[
                (1, Some((CaptureScope::Window, PasswordCheck::Ok))),
                (
                    3,
                    Some((CaptureScope::MonitorFallback, PasswordCheck::Flagged)),
                ),
            ],
        );
        let steps = step_meta::read_all(dir.path());
        assert_eq!(capture_counts(&shots(&paths), Some(&steps)), counts(&paths));
    }

    #[test]
    fn a_legacy_folder_reports_unknown() {
        let dir = tempdir().unwrap();
        std::fs::write(
            dir.path().join("step_01.json"),
            r#"{"order":1,"timestamp_seconds":1.0,"click_x":null,"click_y":null,"trigger":"enter_key"}"#,
        )
        .unwrap();
        let paths = recording(dir.path(), &[(1, None), (2, None)]);
        let (scopes, checks, _) = counts(&paths);
        assert_eq!(scopes["unknown"], 2);
        assert_eq!(checks["unknown"], 2);
    }

    #[test]
    fn a_screenshot_without_a_sidecar_counts_as_unknown() {
        let dir = tempdir().unwrap();
        let paths = recording(
            dir.path(),
            &[
                (1, Some((CaptureScope::Window, PasswordCheck::Ok))),
                (2, None),
            ],
        );
        let (scopes, checks, _) = counts(&paths);
        assert_eq!(
            (scopes["window"].clone(), scopes["unknown"].clone()),
            (1.into(), 1.into())
        );
        assert_eq!(
            (checks["ok"].clone(), checks["unknown"].clone()),
            (1.into(), 1.into())
        );
    }
}
