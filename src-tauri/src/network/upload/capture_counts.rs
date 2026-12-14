//! The per-value counts of how an upload's screenshots were protected.

use super::UploadScreenshot;
use crate::output::step_meta::{CaptureScope, PasswordCheck, StepMeta};

/// How the uploaded screenshots were protected, counted per value
/// (privacy-capture D9), and how many came from a partial window list. Taken
/// from the steps' records, never from settings, so a regenerated recording
/// reports what it recorded. Without records that pair one to one with the
/// screenshots, every screenshot counts as `unknown`: absence of a record is
/// never taken as safe.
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
        _ => vec![StepMeta::default(); screenshots.len()],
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

    fn step(order: u32, scope: CaptureScope, check: PasswordCheck) -> StepMeta {
        StepMeta {
            order,
            capture_scope: scope,
            password_check: check,
            ..Default::default()
        }
    }

    fn shots(steps: &[StepMeta]) -> Vec<UploadScreenshot> {
        steps
            .iter()
            .map(|s| UploadScreenshot {
                order: s.order,
                bytes: Vec::new(),
            })
            .collect()
    }

    fn counts(steps: &[StepMeta]) -> (serde_json::Value, serde_json::Value, usize) {
        capture_counts(&shots(steps), Some(steps))
    }

    /// The spec's "default settings" scenario: five window steps, one flagged.
    #[test]
    fn a_normal_recording_is_counted_from_its_steps() {
        let mut steps: Vec<_> = (1..=4)
            .map(|n| step(n, CaptureScope::Window, PasswordCheck::Ok))
            .collect();
        steps.push(step(5, CaptureScope::Window, PasswordCheck::Flagged));
        let (scopes, checks, _) = counts(&steps);
        assert_eq!(scopes["window"], 5);
        assert_eq!(scopes["unknown"], 0);
        assert_eq!(checks["ok"], 4);
        assert_eq!(checks["flagged"], 1);
    }

    /// Counted apart from the password checks, with masking off too (#57).
    #[test]
    fn steps_from_a_partial_window_list_are_counted() {
        let steps: Vec<_> = [(1, true), (2, false), (3, true)]
            .into_iter()
            .map(|(order, partial)| StepMeta {
                window_list_partial: partial,
                ..step(order, CaptureScope::Monitor, PasswordCheck::Off)
            })
            .collect();
        let (_, checks, partial) = counts(&steps);
        assert_eq!(partial, 2);
        assert_eq!(checks["off"], 3);
        assert_eq!(checks["flagged"], 0);
    }

    #[test]
    fn every_value_is_counted_under_its_own_key() {
        let steps = [
            step(1, CaptureScope::Monitor, PasswordCheck::Off),
            step(3, CaptureScope::MonitorFallback, PasswordCheck::Ok),
        ];
        let (scopes, checks, _) = counts(&steps);
        assert_eq!(
            (
                scopes["monitor"].clone(),
                scopes["monitor_fallback"].clone()
            ),
            (1.into(), 1.into())
        );
        assert_eq!(
            (checks["off"].clone(), checks["ok"].clone()),
            (1.into(), 1.into())
        );
    }

    /// Without records that pair with the screenshots, nothing is taken as
    /// safe.
    #[test]
    fn screenshots_without_paired_records_count_as_unknown() {
        let steps = [step(1, CaptureScope::Window, PasswordCheck::Ok)];
        let two = shots(&[steps[0].clone(), StepMeta::default()]);
        for records in [None, Some(&steps[..])] {
            let (scopes, checks, partial) = capture_counts(&two, records);
            assert_eq!(
                (scopes["unknown"].clone(), scopes["window"].clone()),
                (2.into(), 0.into())
            );
            assert_eq!(checks["unknown"], 2);
            assert_eq!(partial, 0);
        }
    }
}
