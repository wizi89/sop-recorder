use serde::{Deserialize, Serialize};

use crate::capture::screenshot::MarkerBox;

/// Per-screenshot metadata: kept with each step in the recording file, and
/// sent with the upload as `metadata.steps`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct StepMeta {
    pub order: u32,
    pub timestamp_seconds: f64,
    pub click_x: Option<i32>,
    pub click_y: Option<i32>,
    pub trigger: String,
    /// Where the click marker was drawn, in the saved image's pixels. Absent for
    /// keypress steps, which draw none.
    ///
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker_box: Option<MarkerBox>,
    /// What the saved image covers (design D7). A missing value reads as
    /// `unknown` and is marked on the review screen rather than assumed safe.
    #[serde(default)]
    pub capture_scope: CaptureScope,
    #[serde(default)]
    pub password_check: PasswordCheck,
    /// The window list behind this step was partial (the `EnumWindows`
    /// fallback left out shell windows such as notifications), so masking
    /// foreign windows may have missed one. Recorded apart from
    /// `password_check` because it applies with masking on or off. Absent when
    /// false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub window_list_partial: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CaptureScope {
    Window,
    Monitor,
    MonitorFallback,
    /// Also what a value from a newer build reads as, so one unrecognised
    /// value does not make the whole step unreadable.
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PasswordCheck {
    Ok,
    Flagged,
    Off,
    #[default]
    #[serde(other)]
    Unknown,
}

impl CaptureScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Window => "window",
            Self::Monitor => "monitor",
            Self::MonitorFallback => "monitor_fallback",
            Self::Unknown => "unknown",
        }
    }
}

impl PasswordCheck {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Flagged => "flagged",
            Self::Off => "off",
            Self::Unknown => "unknown",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_capture_record_reads_as_unknown() {
        let meta: StepMeta = serde_json::from_str(
            r#"{"order":1,"timestamp_seconds":1.5,"click_x":320,"click_y":480,"trigger":"mouse_click"}"#,
        )
        .unwrap();
        assert_eq!(meta.capture_scope, CaptureScope::Unknown);
        assert_eq!(meta.password_check, PasswordCheck::Unknown);
        assert!(!meta.window_list_partial);
    }

    /// A value only a newer build knows must not make the step unreadable.
    #[test]
    fn an_unrecognised_capture_record_reads_as_unknown() {
        assert_eq!(
            serde_json::from_str::<CaptureScope>(r#""region""#).unwrap(),
            CaptureScope::Unknown
        );
        assert_eq!(
            serde_json::from_str::<PasswordCheck>(r#""partial""#).unwrap(),
            PasswordCheck::Unknown
        );
    }
}
