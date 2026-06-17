// Composer scanner: checks the minimum-release-age cooldown in the global
// `config.json` and in project `composer.json` files.
//
// Composer's `config.minimum-release-age.minimum-age` (a relative duration like
// "7 days") is the supply-chain cooldown. It is proposed for Composer 2.11
// (composer/composer#12692); no released Composer (<= 2.10) supports it, so on
// those versions the setting is reported as Unsupported and never offered as an
// actionable fix (see the version-gating note in AGENTS.md).

use std::path::Path;

use super::config::read_json_nested_value;
use super::date::parse_relative_days;
use super::detect::get_delay_days;
use super::types::{gate_min_version, missing_status_for_path, CheckStatus, Recommendation};
use super::version::extract_version_str;

/// Minimum Composer version that supports `minimum-release-age` (targets 2.11).
const COMPOSER_MIN_MAJOR: u64 = 2;
const COMPOSER_MIN_MINOR: u64 = 11;

/// Cooldown key, dotted relative to the JSON `config` object.
pub(crate) const COOLDOWN_KEY: &str = "minimum-release-age.minimum-age";

pub fn scan(path: &Path, version: &str) -> Vec<Recommendation> {
    let days = get_delay_days();
    let ver = extract_version_str(version);

    let val = read_json_nested_value(path, &["config", "minimum-release-age", "minimum-age"]);
    let status = match &val {
        // Exact policy: only the requested rolling duration is OK. Any other
        // form (an absolute form, or a different number of days) is flagged.
        Some(v) => match parse_relative_days(v) {
            Some(d) if d == days => CheckStatus::Ok(v.clone()),
            _ => CheckStatus::WrongValue(v.clone()),
        },
        None => missing_status_for_path(path),
    };

    let rec = Recommendation {
        key: COOLDOWN_KEY.into(),
        description: format!("Delay new versions by {days} days"),
        expected: format!("{days} days"),
        status,
    };

    let rec = gate_min_version(rec, "composer", COMPOSER_MIN_MAJOR, COMPOSER_MIN_MINOR, ver);

    vec![rec]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;

    fn tmp_json(content: &str) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir()
            .join(format!("depsguard_composer_test_{id}_{}_{n}", std::process::id()));
        let mut f = fs::File::create(&path).unwrap();
        f.write_all(content.as_bytes()).unwrap();
        path
    }

    fn configured(age: &str) -> String {
        format!(
            "{{\n    \"config\": {{\n        \"minimum-release-age\": {{\n            \"minimum-age\": \"{age}\"\n        }}\n    }}\n}}\n"
        )
    }

    #[test]
    fn correct_cooldown_is_ok_on_supported_version() {
        let p = tmp_json(&configured("7 days"));
        let rec = &scan(&p, "2.11.0")[0];
        assert!(rec.status.is_ok());
        assert!(!rec.needs_fix());
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn wrong_cooldown_is_flagged_on_supported_version() {
        let p = tmp_json(&configured("14 days"));
        let rec = &scan(&p, "2.11.0")[0];
        assert!(matches!(rec.status, CheckStatus::WrongValue(_)));
        assert!(rec.needs_fix());
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn missing_cooldown_is_actionable_on_supported_version() {
        let p = tmp_json("{\n    \"name\": \"vendor/app\"\n}\n");
        let rec = &scan(&p, "2.11.0")[0];
        assert!(matches!(rec.status, CheckStatus::Missing));
        assert!(rec.needs_fix());
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn unsupported_on_released_composer_is_never_actionable() {
        // Composer 2.10 has no minimum-release-age: must be informational only.
        let p = tmp_json("{\n    \"name\": \"vendor/app\"\n}\n");
        let rec = &scan(&p, "2.10.1")[0];
        assert!(rec.status.is_unsupported());
        assert!(!rec.needs_fix());
        let _ = fs::remove_file(&p);
    }
}
