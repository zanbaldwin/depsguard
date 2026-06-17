// Version detection and global settings (skip-search, delay-days, exclusions).

use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use super::types::ManagerKind;

static SKIP_SEARCH: AtomicBool = AtomicBool::new(false);
static DELAY_DAYS_SETTING: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(7);
static EXCLUDED_MANAGERS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Enable or disable the `--no-search` flag (skip repo config file discovery).
pub fn set_skip_search(skip: bool) {
    SKIP_SEARCH.store(skip, Ordering::Relaxed);
}

/// Check whether repo config search is disabled.
pub fn skip_search_enabled() -> bool {
    SKIP_SEARCH.load(Ordering::Relaxed)
}

/// Set the minimum release age in days (default: 7).
pub fn set_delay_days(days: u64) {
    DELAY_DAYS_SETTING.store(days, Ordering::Relaxed);
}

/// Get the currently configured release delay in days.
pub fn get_delay_days() -> u64 {
    DELAY_DAYS_SETTING.load(Ordering::Relaxed)
}

/// Set the list of excluded manager names.
pub fn set_excluded_managers(names: Vec<String>) {
    *EXCLUDED_MANAGERS.lock().unwrap_or_else(|e| e.into_inner()) = names;
}

/// Check whether a manager kind is excluded by the user.
pub fn is_excluded(kind: ManagerKind) -> bool {
    let excluded = EXCLUDED_MANAGERS.lock().unwrap_or_else(|e| e.into_inner());
    if excluded.is_empty() {
        return false;
    }
    let name = kind.name();
    excluded.iter().any(|e| {
        e.eq_ignore_ascii_case(name)
            || ((kind == ManagerKind::PnpmWorkspace || kind == ManagerKind::PnpmGlobal)
                && e.eq_ignore_ascii_case("pnpm"))
    })
}

/// Detect the installed version of a package manager by running `<name> --version`.
pub fn detect_version(name: &str) -> Option<String> {
    let result = Command::new(name).arg("--version").output();
    let output = match result {
        Ok(o) if o.status.success() => o,
        _ if cfg!(target_os = "windows") => Command::new(format!("{name}.cmd"))
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success())?,
        _ => return None,
    };
    String::from_utf8(output.stdout)
        .ok()
        .map(|s| s.trim().to_string())
}

/// Candidate ways to invoke Composer, in priority order: `composer` on the PATH,
/// `composer.bat` on Windows, then a project-local `composer.phar` run through
/// PHP. Shared by version detection and home-directory resolution so both honour
/// the same lookup rules.
pub(super) fn composer_invocations() -> Vec<Command> {
    let mut cmds = vec![Command::new("composer")];
    if cfg!(target_os = "windows") {
        cmds.push(Command::new("composer.bat"));
    }
    if Path::new("composer.phar").exists() {
        let mut php = Command::new("php");
        php.arg("composer.phar");
        cmds.push(php);
    }
    cmds
}

/// Detect Composer's version, trying each invocation in [`composer_invocations`].
/// Unlike the generic [`detect_version`], this also finds a project-local
/// `composer.phar` when `composer` is not on the PATH (PHP must be installed).
pub fn detect_composer_version() -> Option<String> {
    for mut cmd in composer_invocations() {
        let Ok(output) = cmd.arg("--version").output() else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        if let Ok(s) = String::from_utf8(output.stdout) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}
