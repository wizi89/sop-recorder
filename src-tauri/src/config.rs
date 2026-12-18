pub const API_URL_PROD: &str = "https://api.wizimate.com";
pub const API_URL_DEV: &str = "http://localhost:8000";
pub const API_URL_STAGING: &str = "https://api.staging.cogniclone.ai";
pub const WEBAPP_URL_PROD: &str = "https://app.cogniclone.ai";
pub const WEBAPP_URL_DEV: &str = "http://localhost:3000";
pub const WEBAPP_URL_STAGING: &str = "https://staging.cogniclone.ai";

/// Stable channel. GitHub's `releases/latest` deliberately skips prereleases,
/// so a beta tag can never reach a user on this endpoint.
pub const UPDATE_ENDPOINT_STABLE: &str =
    "https://github.com/wizi89/sop-recorder/releases/latest/download/latest.json";
/// Beta channel. A rolling `beta` release that CI clobbers on every tag,
/// stable ones included -- otherwise a tester who took 0.19.0-rc.1 would be
/// stranded below 0.19.0, which sorts higher under semver and would never be
/// offered on a channel that only carried prereleases.
pub const UPDATE_ENDPOINT_BETA: &str =
    "https://github.com/wizi89/sop-recorder/releases/download/beta/latest.json";

pub fn update_endpoint(beta: bool) -> &'static str {
    if beta {
        UPDATE_ENDPOINT_BETA
    } else {
        UPDATE_ENDPOINT_STABLE
    }
}

/// Whether this build may talk to a `Local` backend: only a debug build.
///
/// Dev and installed builds share `settings.json` (it is keyed by the bundle
/// identifier), so a `Local` picked during development is still in the store
/// when a release build starts. A release build must never send a password,
/// a token or a recording to whatever listens on localhost because of it.
pub const LOCAL_TARGET_ALLOWED: bool = cfg!(debug_assertions);

/// The persisted `upload_target`, validated: `Staging`, or `Local` when
/// `local_allowed`; anything else is no choice, which means production.
pub fn validate_upload_target(raw: Option<&str>, local_allowed: bool) -> Option<&'static str> {
    match raw {
        Some("Staging") => Some("Staging"),
        Some("Local") if local_allowed => Some("Local"),
        _ => None,
    }
}

/// The one validator every reader of the persisted `upload_target` goes
/// through, with this build's policy.
pub fn upload_target(raw: Option<&str>) -> Option<&'static str> {
    validate_upload_target(raw, LOCAL_TARGET_ALLOWED)
}

/// Pure mapping from upload target to compile-time default URL. Hermetic:
/// does not consult environment or config file. Used by tests; callers should
/// prefer `webapp_url_for_target`, which also honors runtime overrides.
fn webapp_url_default(upload_target: Option<&str>) -> &'static str {
    match upload_target {
        Some("Local") => WEBAPP_URL_DEV,
        Some("Staging") => WEBAPP_URL_STAGING,
        _ => WEBAPP_URL_PROD,
    }
}

pub fn webapp_url_for_target(upload_target: Option<&str>) -> &'static str {
    if let Some(url) = crate::runtime_config::runtime().webapp_url.as_deref() {
        return url;
    }
    webapp_url_default(self::upload_target(upload_target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_endpoint_defaults_to_stable() {
        assert_eq!(update_endpoint(false), UPDATE_ENDPOINT_STABLE);
        assert_eq!(update_endpoint(true), UPDATE_ENDPOINT_BETA);
    }

    /// The stable endpoint has to stay on `releases/latest`: that is the only
    /// thing keeping prereleases away from users who did not opt in.
    #[test]
    fn stable_endpoint_uses_releases_latest() {
        assert!(UPDATE_ENDPOINT_STABLE.contains("/releases/latest/"));
        assert!(!UPDATE_ENDPOINT_BETA.contains("/releases/latest/"));
    }

    #[test]
    fn webapp_url_defaults_to_prod() {
        assert_eq!(webapp_url_default(None), WEBAPP_URL_PROD);
    }

    #[test]
    fn webapp_url_local_target_returns_dev() {
        assert_eq!(webapp_url_default(Some("Local")), WEBAPP_URL_DEV);
    }

    #[test]
    fn webapp_url_staging_target_returns_staging() {
        assert_eq!(webapp_url_default(Some("Staging")), WEBAPP_URL_STAGING);
    }

    #[test]
    fn webapp_url_production_target_returns_prod() {
        assert_eq!(webapp_url_default(Some("Production")), WEBAPP_URL_PROD);
    }

    /// A release build reading a store that a dev build left on `Local` ends
    /// up on production, never on localhost.
    #[test]
    fn release_policy_drops_persisted_local() {
        assert_eq!(validate_upload_target(Some("Local"), false), None);
        assert_eq!(
            webapp_url_default(validate_upload_target(Some("Local"), false)),
            WEBAPP_URL_PROD
        );
    }

    #[test]
    fn debug_policy_keeps_local_and_staging() {
        assert_eq!(validate_upload_target(Some("Local"), true), Some("Local"));
        assert_eq!(
            validate_upload_target(Some("Staging"), false),
            Some("Staging")
        );
        assert_eq!(validate_upload_target(Some("Production"), true), None);
        assert_eq!(validate_upload_target(None, true), None);
    }

    /// The shipped path, with this build's policy: under `cargo test` a
    /// debug build keeps `Local`, under `--release` it is dropped.
    #[test]
    fn the_shipped_validator_keeps_local_only_in_debug_builds() {
        let expected = if cfg!(debug_assertions) {
            Some("Local")
        } else {
            None
        };
        assert_eq!(upload_target(Some("Local")), expected);
        assert_eq!(upload_target(Some("Staging")), Some("Staging"));
    }

    #[test]
    fn webapp_url_unknown_target_returns_prod() {
        assert_eq!(webapp_url_default(Some("unknown")), WEBAPP_URL_PROD);
    }
}
