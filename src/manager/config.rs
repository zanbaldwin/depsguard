// Config file readers: flat (INI), TOML, YAML, JSON/JSONC, and Dependabot YAML.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::types::{missing_status_for_path, CheckStatus, Recommendation};

// ── Flat (INI-style) config ──────────────────────────────────────────

/// Read a flat key=value config file (.npmrc style). Ignores comments (#/;).
pub fn read_flat_config(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(content) = fs::read_to_string(path) else {
        return map;
    };
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            // Only strip comments where # is preceded by whitespace, to preserve
            // URL fragments and other values containing #.
            let v = if let Some(pos) = v.find(" #").or_else(|| v.find("\t#")) {
                &v[..pos]
            } else {
                v
            };
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

/// Check a flat config key for an exact match.
pub fn check_flat(
    path: &Path,
    cfg: &HashMap<String, String>,
    key: &str,
    expected: &str,
    desc: &str,
) -> Recommendation {
    let status = match cfg.get(key) {
        Some(v) if v == expected => CheckStatus::Ok(v.clone()),
        Some(v) => CheckStatus::WrongValue(v.clone()),
        None => missing_status_for_path(path),
    };
    Recommendation {
        key: key.into(),
        description: desc.into(),
        expected: expected.into(),
        status,
    }
}

/// Check a flat config key as an integer equal to the exact target.
pub fn check_flat_exact_int(
    path: &Path,
    cfg: &HashMap<String, String>,
    key: &str,
    expected: u64,
    desc: &str,
) -> Recommendation {
    let status = match cfg.get(key) {
        Some(v) => match v.parse::<u64>() {
            Ok(n) if n == expected => CheckStatus::Ok(v.clone()),
            _ => CheckStatus::WrongValue(v.clone()),
        },
        None => missing_status_for_path(path),
    };
    Recommendation {
        key: key.into(),
        description: desc.into(),
        expected: expected.to_string(),
        status,
    }
}

// ── TOML config ──────────────────────────────────────────────────────

/// Read a TOML value from a simple TOML file. Supports `key = value` and `[section]`.
/// For nested keys use "section.key" notation.
pub fn read_toml_value(path: &Path, dotted_key: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let parts: Vec<&str> = dotted_key.splitn(2, '.').collect();
    let (target_section, target_key) = if parts.len() == 2 {
        (Some(parts[0]), parts[1])
    } else {
        (None, parts[0])
    };

    let mut current_section: Option<&str> = None;
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            current_section = Some(inner.trim());
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            // Only strip comments where # is preceded by whitespace, to preserve
            // URL fragments and other values containing #.
            let v = if let Some(pos) = v.find(" #").or_else(|| v.find("\t#")) {
                &v[..pos]
            } else {
                v
            };
            let v = v.trim().trim_matches('"').trim_matches('\'');
            if current_section == target_section && k == target_key {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Read a value from an INI / Python-`configparser` file (pip.conf / pip.ini).
///
/// Matches configparser's default semantics, which differ from TOML:
/// - both `=` and `:` are key/value delimiters (first one wins);
/// - only whole-line comments are recognized (`#` or `;` at the start of a
///   line); inline comments are NOT stripped — the value is the full remainder
///   of the line, so `key = P7D ; note` has the literal value `P7D ; note`;
/// - values are not unquoted.
///
/// Use `section.key` notation for sectioned keys (e.g. `install.uploaded-prior-to`).
pub fn read_ini_value(path: &Path, dotted_key: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let parts: Vec<&str> = dotted_key.splitn(2, '.').collect();
    let (target_section, target_key) = if parts.len() == 2 {
        (Some(parts[0]), parts[1])
    } else {
        (None, parts[0])
    };

    let mut current_section: Option<&str> = None;
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            current_section = Some(inner.trim());
            continue;
        }
        // configparser accepts either `=` or `:`; the earliest delimiter wins.
        if let Some(pos) = line.find(['=', ':']) {
            let k = line[..pos].trim();
            let v = line[pos + 1..].trim();
            if current_section == target_section && k == target_key {
                return Some(v.to_string());
            }
        }
    }
    None
}

// ── YAML config ──────────────────────────────────────────────────────

/// Read a top-level key from a simple YAML file.
pub fn read_yaml_value(path: &Path, key: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.is_empty() {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let k = k.trim();
            if k == key {
                // Only strip comments where # is preceded by whitespace, to preserve
                // URL fragments and other values containing #.
                let v = if let Some(pos) = v.find(" #").or_else(|| v.find("\t#")) {
                    &v[..pos]
                } else {
                    v
                };
                let v = v.trim().trim_matches('"').trim_matches('\'');
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Check mode for YAML values.
pub enum YamlCheck {
    Exact,
    ExactInt(u64),
}

/// Check a YAML config key using the given mode.
pub fn check_yaml(
    path: &Path,
    key: &str,
    expected: &str,
    desc: &str,
    check: YamlCheck,
) -> Recommendation {
    let val = read_yaml_value(path, key);
    let status = match (&val, &check) {
        (None, _) => missing_status_for_path(path),
        (Some(v), YamlCheck::Exact) if v == expected => CheckStatus::Ok(v.clone()),
        (Some(v), YamlCheck::ExactInt(want)) => match v.parse::<u64>() {
            Ok(n) if n == *want => CheckStatus::Ok(v.clone()),
            _ => CheckStatus::WrongValue(v.clone()),
        },
        (Some(v), _) => CheckStatus::WrongValue(v.clone()),
    };
    Recommendation {
        key: key.into(),
        description: desc.into(),
        expected: expected.into(),
        status,
    }
}

// ── JSON/JSONC config ────────────────────────────────────────────────

/// Read a top-level string value from a simple JSON/JSONC file.
pub fn read_json_string_value(path: &Path, key: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let needle = format!("\"{}\"", key);
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        if !trimmed.starts_with(&needle) {
            continue;
        }
        let after = trimmed[needle.len()..].trim();
        let after = after.strip_prefix(':')?;
        let after = after.trim().trim_end_matches(',');
        let val = after.trim().trim_matches('"');
        return Some(val.to_string());
    }
    None
}

/// Read a nested value from a pretty-printed JSON file by key path, e.g.
/// `["config", "minimum-release-age", "minimum-age"]` from a `composer.json`.
///
/// Returns the raw scalar token: a quoted string's contents (without the quotes),
/// or a bare literal such as `true` / `false` / a number. If the addressed key
/// holds an object or array, returns the opening bracket (`"{"` / `"["`) so a
/// caller can distinguish "configured as a container" from a specific scalar
/// (e.g. `allow-plugins: {}` vs `allow-plugins: true`).
///
/// Line-oriented: it tracks object nesting via a stack of frames (the root and
/// every named descent), so arrays and objects elsewhere in the document do not
/// produce false matches. It targets conventionally pretty-printed JSON (one key
/// per line, objects opening with a trailing `{`) — what Composer writes and what
/// hand-authored `composer.json` uses. Minified single-line JSON is not parsed.
pub fn read_json_nested_value(path: &Path, key_path: &[&str]) -> Option<String> {
    if key_path.is_empty() {
        return None;
    }
    let content = fs::read_to_string(path).ok()?;
    // Expected frames for the target's parent: the root (`None`) then each
    // ancestor key. The leaf is matched separately.
    let mut expected: Vec<Option<&str>> = Vec::with_capacity(key_path.len());
    expected.push(None);
    for k in &key_path[..key_path.len() - 1] {
        expected.push(Some(*k));
    }
    let leaf = key_path[key_path.len() - 1];

    let braces = |s: &str, c: char| s.chars().filter(|&x| x == c).count();
    let balanced = |s: &str| braces(s, '{') == braces(s, '}') && braces(s, '[') == braces(s, ']');

    // Each frame is the key we descended under (`None` for the root, an array, or
    // an unnamed object such as an array element).
    let mut stack: Vec<Option<String>> = Vec::new();
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        // A leading close bracket unwinds the frame it closes.
        if line.starts_with('}') || line.starts_with(']') {
            stack.pop();
            continue;
        }
        // `"key": <value>` ?
        let parsed = line
            .strip_prefix('"')
            .and_then(|r| r.split_once('"'))
            .and_then(|(k, after)| after.trim_start().strip_prefix(':').map(|v| (k, v.trim())));
        if let Some((key, value)) = parsed {
            let here_matches = stack.len() == expected.len()
                && stack
                    .iter()
                    .zip(expected.iter())
                    .all(|(f, e)| f.as_deref() == *e)
                && key == leaf;
            let opens_obj = value.starts_with('{');
            let opens_arr = value.starts_with('[');
            if opens_obj || opens_arr {
                if here_matches {
                    return Some(if opens_obj { "{" } else { "[" }.to_string());
                }
                // Descend only when the container stays open past this line.
                if !balanced(value) {
                    stack.push(if opens_obj { Some(key.to_string()) } else { None });
                }
                continue;
            }
            if here_matches {
                let v = value.trim_end_matches(',').trim();
                let v = v
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .unwrap_or(v);
                return Some(v.to_string());
            }
            continue;
        }
        // A bare container open: the root object, or an array element.
        if (line.starts_with('{') || line.starts_with('[')) && !balanced(line) {
            stack.push(None);
        }
    }
    None
}

// ── Dependabot YAML ──────────────────────────────────────────────────

/// A parsed update entry from a dependabot.yml file.
#[derive(Debug, Clone)]
pub struct DependabotEntry {
    pub ecosystem: String,
    pub directory: String,
    pub cooldown_default_days: Option<u64>,
}

/// Parse all `updates` entries from a dependabot.yml file.
pub fn read_dependabot_entries(path: &Path) -> Vec<DependabotEntry> {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let lines: Vec<&str> = content.lines().collect();
    let mut entries = Vec::new();

    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.starts_with("- package-ecosystem:")
            || trimmed.starts_with("- package-ecosystem :")
        {
            let ecosystem = trimmed
                .split_once(':')
                .map(|(_, v)| v.trim().trim_matches('"').trim_matches('\'').to_string())
                .unwrap_or_default();
            let entry_indent = lines[i].len() - lines[i].trim_start().len();
            let prop_indent = entry_indent + 2;

            let mut directory = String::from("/");
            let mut cooldown_days: Option<u64> = None;
            let mut j = i + 1;
            while j < lines.len() {
                let line = lines[j];
                let line_trimmed = line.trim();
                if line_trimmed.is_empty() || line_trimmed.starts_with('#') {
                    j += 1;
                    continue;
                }
                let line_indent = line.len() - line.trim_start().len();
                if line_indent <= entry_indent && line_trimmed.starts_with('-') {
                    break;
                }
                if line_indent == 0
                    && !line_trimmed.starts_with('-')
                    && !line_trimmed.starts_with('#')
                {
                    break;
                }
                if line_trimmed.starts_with("directory:") && line_indent == prop_indent {
                    if let Some((_, v)) = line_trimmed.split_once(':') {
                        directory = v.trim().trim_matches('"').trim_matches('\'').to_string();
                    }
                }
                if line_trimmed == "cooldown:" && line_indent >= prop_indent {
                    let cooldown_indent = line_indent;
                    let mut k = j + 1;
                    while k < lines.len() {
                        let cl = lines[k];
                        let cl_trimmed = cl.trim();
                        if cl_trimmed.is_empty() || cl_trimmed.starts_with('#') {
                            k += 1;
                            continue;
                        }
                        let cl_indent = cl.len() - cl.trim_start().len();
                        if cl_indent <= cooldown_indent {
                            break;
                        }
                        if cl_trimmed.starts_with("default-days:") {
                            if let Some(val) = cl_trimmed.split_once(':').map(|(_, v)| v.trim()) {
                                cooldown_days = val.parse().ok();
                            }
                        }
                        k += 1;
                    }
                }
                j += 1;
            }
            entries.push(DependabotEntry {
                ecosystem,
                directory,
                cooldown_default_days: cooldown_days,
            });
            i = j;
        } else {
            i += 1;
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tmp_json(content: &str) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("depsguard_json_test_{id}_{}_{n}", std::process::id()));
        let mut f = fs::File::create(&path).unwrap();
        f.write_all(content.as_bytes()).unwrap();
        path
    }

    const COMPOSER: &str = r#"{
    "name": "vendor/app",
    "require": {
        "php": ">=8.2"
    },
    "authors": [
        {
            "name": "Jane"
        }
    ],
    "config": {
        "allow-plugins": true,
        "sort-packages": true,
        "minimum-release-age": {
            "minimum-age": "7 days"
        }
    }
}
"#;

    #[test]
    fn reads_deeply_nested_string() {
        let p = tmp_json(COMPOSER);
        assert_eq!(
            read_json_nested_value(&p, &["config", "minimum-release-age", "minimum-age"]),
            Some("7 days".to_string())
        );
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn reads_nested_boolean_literal() {
        let p = tmp_json(COMPOSER);
        assert_eq!(
            read_json_nested_value(&p, &["config", "allow-plugins"]),
            Some("true".to_string())
        );
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn absent_nested_key_is_none() {
        let p = tmp_json("{\n    \"config\": {\n        \"sort-packages\": true\n    }\n}\n");
        assert_eq!(
            read_json_nested_value(&p, &["config", "minimum-release-age", "minimum-age"]),
            None
        );
        assert_eq!(read_json_nested_value(&p, &["config", "allow-plugins"]), None);
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn empty_object_value_reports_container_not_scalar() {
        let p = tmp_json("{\n    \"config\": {\n        \"allow-plugins\": {}\n    }\n}\n");
        assert_eq!(
            read_json_nested_value(&p, &["config", "allow-plugins"]),
            Some("{".to_string())
        );
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn array_elsewhere_does_not_cause_false_match() {
        // A `name` key inside the `authors` array must not be mistaken for a
        // top-level or config-level `name`.
        let p = tmp_json(COMPOSER);
        assert_eq!(
            read_json_nested_value(&p, &["config", "name"]),
            None,
            "config.name does not exist; the authors[].name must not leak"
        );
        let _ = fs::remove_file(&p);
    }
}
