//! Read `; @key: value` headers from AHK scriptlets.

use std::collections::HashMap;
use std::path::Path;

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
