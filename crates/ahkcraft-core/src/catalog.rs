//! Scriptlet catalog from `metadata.json` and depot scans (works when the bridge is down).

use crate::header::read_description;
use crate::AhkError;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptletRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub hotkeys: String,
    pub running: bool,
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
struct CatalogFile {
    #[serde(default)]
    plugins: HashMap<String, PluginEntry>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CatalogPlugin {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub hotkeys: Vec<String>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub priority: i64,
    #[serde(default)]
    pub tags: Vec<String>,
}

type PluginEntry = CatalogPlugin;

fn metadata_path(depot: &Path) -> PathBuf {
    depot.join("scriptlets").join("metadata.json")
}

/// Some Windows editors put a byte order mark in front, which is not JSON.
fn read_metadata(path: &Path) -> Result<String, AhkError> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| AhkError::Depot(format!("read {}: {e}", path.display())))?;
    Ok(text.trim_start_matches('\u{feff}').to_string())
}

pub fn load_plugins_map(depot: &Path) -> Result<HashMap<String, CatalogPlugin>, AhkError> {
    load_plugins(depot)
}

pub fn save_plugin_entry(
    depot: &Path,
    plugin_id: &str,
    entry: &CatalogPlugin,
) -> Result<(), AhkError> {
    let path = metadata_path(depot);
    let mut root: serde_json::Value = if path.is_file() {
        let text = read_metadata(&path)?;
        serde_json::from_str(&text)
            .map_err(|e| AhkError::Depot(format!("parse metadata.json: {e}")))?
    } else {
        json!({ "plugins": {}, "categories": {}, "settings": {} })
    };
    let Some(plugins) = root.get_mut("plugins") else {
        return Err(AhkError::Depot(
            "metadata.json missing plugins object".into(),
        ));
    };
    let Some(map) = plugins.as_object_mut() else {
        return Err(AhkError::Depot(
            "metadata.json plugins not an object".into(),
        ));
    };
    map.insert(
        plugin_id.to_string(),
        serde_json::to_value(entry)
            .map_err(|e| AhkError::Depot(format!("serialize plugin entry: {e}")))?,
    );
    let out = serde_json::to_string_pretty(&root)
        .map_err(|e| AhkError::Depot(format!("encode metadata.json: {e}")))?;
    std::fs::write(&path, out + "\n")
        .map_err(|e| AhkError::Depot(format!("write {}: {e}", path.display())))?;
    Ok(())
}

fn load_plugins(depot: &Path) -> Result<HashMap<String, PluginEntry>, AhkError> {
    let path = metadata_path(depot);
    if !path.is_file() {
        return Ok(HashMap::new());
    }
    let text = read_metadata(&path)?;
    let parsed: CatalogFile = serde_json::from_str(&text)
        .map_err(|e| AhkError::Depot(format!("parse metadata.json: {e}")))?;
    Ok(parsed.plugins)
}

fn should_skip(path: &Path) -> bool {
    // The folder's own name only: the library itself may lie below a folder called `lib`.
    path.file_name().and_then(OsStr::to_str).is_some_and(|n| {
        ["v1", "lib", "_archive"]
            .iter()
            .any(|s| n.eq_ignore_ascii_case(s))
    })
}

fn hotkeys_line(entry: Option<&PluginEntry>) -> String {
    entry
        .map(|p| {
            p.hotkeys
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

fn row_from_plugin(id: &str, plugin: &PluginEntry, running: bool) -> ScriptletRow {
    let name = if plugin.name.is_empty() {
        id.replace('_', " ")
    } else {
        plugin.name.clone()
    };
    let category = if plugin.category.is_empty() {
        "utilities".to_string()
    } else {
        plugin.category.clone()
    };
    ScriptletRow {
        id: id.to_string(),
        name,
        description: plugin.description.clone(),
        category,
        hotkeys: hotkeys_line(Some(plugin)),
        running,
        enabled: plugin.enabled,
    }
}

fn row_from_file(
    id: &str,
    path: &Path,
    plugins: &HashMap<String, PluginEntry>,
    running: bool,
) -> ScriptletRow {
    if let Some(plugin) = plugins.get(id) {
        return row_from_plugin(id, plugin, running);
    }
    ScriptletRow {
        id: id.to_string(),
        name: id.replace(['_', '-'], " "),
        description: read_description(path)
            .unwrap_or_else(|| format!("Run {}", id.replace(['_', '-'], " "))),
        category: "utilities".to_string(),
        hotkeys: String::new(),
        running,
        enabled: true,
    }
}

/// Resolve `scriptlets/<id>.ahk`, or the script of that name in a subfolder.
/// An unknown id gives the place where a draft of that name would be.
pub fn scriptlet_path(depot: &Path, script_id: &str) -> PathBuf {
    let id = script_id.trim().trim_end_matches(".ahk");
    let base = depot.join("scriptlets").join(format!("{id}.ahk"));
    if base.is_file() {
        return base;
    }
    if let Some(path) = scan_paths(depot).ok().and_then(|mut m| m.remove(id)) {
        return path;
    }
    depot
        .join("scriptlets")
        .join("ai_generated")
        .join(format!("{id}.ahk"))
}

/// Walk `scriptlets/` for `*.ahk` (same exclusions as ScriptletCOMBridge).
pub fn scan_depot_scriptlets(depot: &Path) -> Result<Vec<String>, AhkError> {
    Ok(scan_paths(depot)?.into_keys().collect())
}

/// Every script with its place. Of two with the same name the one nearer the top counts.
/// Keep the text of a script beside it as `.ahk.bak`. The old copy is removed first: writing into
/// it would follow a link out of the library.
pub(crate) fn back_up(script: &Path) -> std::io::Result<()> {
    let copy = script.with_extension("ahk.bak");
    match std::fs::remove_file(&copy) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => std::fs::copy(script, copy).map(|_| ()),
    }
}

pub(crate) fn scan_paths(depot: &Path) -> Result<BTreeMap<String, PathBuf>, AhkError> {
    let root = depot.join("scriptlets");
    if !root.is_dir() {
        return Err(AhkError::Depot(format!(
            "missing scriptlets dir: {}",
            root.display()
        )));
    }
    let mut ids = BTreeMap::new();
    scan_dir(&root, &mut ids)?;
    Ok(ids)
}

fn scan_dir(dir: &Path, ids: &mut BTreeMap<String, PathBuf>) -> Result<(), AhkError> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| AhkError::Depot(format!("read dir {}: {e}", dir.display())))?;
    let mut below = Vec::new();
    for entry in entries.flatten() {
        // A link would lead out of the library, and out of the folder an agent may read.
        if entry.file_type().is_ok_and(|kind| kind.is_symlink()) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            if !should_skip(&path) {
                below.push(path);
            }
            continue;
        }
        if path.extension() != Some(OsStr::new("ahk")) {
            continue;
        }
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            ids.entry(stem.to_string()).or_insert_with(|| path.clone());
        }
    }
    below.sort();
    for dir in &below {
        scan_dir(dir, ids)?;
    }
    Ok(())
}

/// Offline catalog: metadata merged over directory scan.
pub fn catalog_from_depot(depot: &Path) -> Result<Vec<ScriptletRow>, AhkError> {
    rows_of(depot, &load_plugins(depot)?)
}

/// The catalog without `metadata.json`.
pub(crate) fn catalog_from_headers(depot: &Path) -> Result<Vec<ScriptletRow>, AhkError> {
    rows_of(depot, &HashMap::new())
}

fn rows_of(
    depot: &Path,
    plugins: &HashMap<String, PluginEntry>,
) -> Result<Vec<ScriptletRow>, AhkError> {
    let paths = scan_paths(depot)?;
    let mut rows: Vec<ScriptletRow> = paths
        .iter()
        .map(|(id, path)| row_from_file(id, path, plugins, false))
        .collect();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(rows)
}

pub fn enrich_rows(
    mut rows: Vec<ScriptletRow>,
    depot: &Path,
) -> Result<Vec<ScriptletRow>, AhkError> {
    let plugins = load_plugins(depot)?;
    for row in &mut rows {
        if let Some(plugin) = plugins.get(&row.id) {
            if !plugin.name.is_empty() {
                row.name = plugin.name.clone();
            }
            if !plugin.description.is_empty() {
                row.description = plugin.description.clone();
            }
            if !plugin.category.is_empty() {
                row.category = plugin.category.clone();
            }
            let hk = hotkeys_line(Some(plugin));
            if !hk.is_empty() {
                row.hotkeys = hk;
            }
            row.enabled = plugin.enabled;
        }
    }
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::{catalog_from_depot, scan_depot_scriptlets};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn metadata_merge_counts_ahk_only() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("ahkcraft-cat-{stamp}"));
        let scripts = root.join("scriptlets");
        fs::create_dir_all(&scripts).ok();
        fs::write(
            scripts.join("metadata.json"),
            r#"{"plugins":{"demo_tool":{"name":"Demo","category":"fun","hotkeys":["^!d"],"description":"A demo","enabled":true}}}"#,
        )
        .ok();
        fs::write(scripts.join("demo_tool.ahk"), "; @description: x").ok();
        fs::write(scripts.join("readme.txt"), "nope").ok();
        let ids = scan_depot_scriptlets(&root).ok();
        assert_eq!(ids.as_deref(), Some(&["demo_tool".to_string()][..]));
        let rows = catalog_from_depot(&root).ok();
        assert_eq!(rows.as_ref().map(|r| r.len()), Some(1));
        if let Some(row) = rows.and_then(|mut v| v.pop()) {
            assert_eq!(row.name, "Demo");
            assert_eq!(row.hotkeys, "^!d");
        }
        fs::remove_dir_all(&root).ok();
    }
}
