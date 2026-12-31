//! Read `; @key: value` headers from AHK scriptlets.

use std::collections::HashMap;
use std::path::Path;

/// All `; @description:` lines among the first 50, joined, as the old bridge showed them.
pub fn read_description(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let parts: Vec<&str> = text
        .lines()
        .take(50)
        .filter_map(|line| line.split_once("@description:"))
        .map(|(_, value)| value.trim())
        .filter(|value| !value.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

pub fn read_file_metadata(path: &Path) -> HashMap<String, String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut out = HashMap::new();
    for line in text.lines().take(80) {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix(';') else {
            continue;
        };
        let rest = rest.trim();
        let Some(after) = rest.strip_prefix('@') else {
            continue;
        };
        let Some((key, val)) = after.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        if !key.is_empty() {
            out.insert(key.to_string(), val.to_string());
        }
    }
    out
}
