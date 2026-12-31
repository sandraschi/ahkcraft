//! HTTP client for ScriptletCOMBridge on port 10764.

use crate::{catalog, AhkError, ScriptletRow};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;
use std::process::Stdio;
use std::thread;
use std::time::Duration;

const DEFAULT_BASE: &str = "http://127.0.0.1:10764";

pub fn bridge_base_url() -> String {
    for key in ["AUTOHOTKEY_BRIDGE_URL", "AHKCRAFT_BRIDGE_URL"] {
        if let Ok(raw) = std::env::var(key) {
            let t = raw.trim().trim_end_matches('/');
            if !t.is_empty() {
                return t.to_string();
            }
        }
    }
    DEFAULT_BASE.to_string()
}

fn full_url(path: &str) -> String {
    let base = bridge_base_url();
    if path.starts_with('/') {
        format!("{base}{path}")
    } else {
        format!("{base}/{path}")
    }
}

pub fn bridge_status_ok() -> bool {
    let url = full_url("/status");
    match ureq::get(&url).call() {
        Ok(resp) => resp.status() == 200,
        Err(_) => false,
    }
}

pub fn bridge_get_text(path: &str) -> Result<String, AhkError> {
    let url = full_url(path);
    let resp = ureq::get(&url)
        .call()
        .map_err(|e| AhkError::Bridge(format!("GET {url}: {e}")))?;
    if resp.status() != 200 {
        return Err(AhkError::Bridge(format!(
            "GET {url}: HTTP {}",
            resp.status()
        )));
    }
    resp.into_string()
        .map_err(|e| AhkError::Bridge(format!("read body {url}: {e}")))
}

#[derive(Debug, Deserialize)]
struct BridgeRow {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    running: bool,
    #[serde(default)]
    enabled: bool,
}

fn parse_scriptlets_value(value: Value) -> Result<Vec<BridgeRow>, AhkError> {
    let arr = match value {
        Value::Array(items) => items,
        Value::Object(_) => vec![value],
        _ => {
            return Err(AhkError::Bridge("unexpected /scriptlets JSON shape".into()));
        }
    };
    let mut out = Vec::new();
    for item in arr {
        let row: BridgeRow = serde_json::from_value(item)
            .map_err(|e| AhkError::Bridge(format!("scriptlet row: {e}")))?;
        if !row.id.is_empty() {
            out.push(row);
        }
    }
    Ok(out)
}

pub fn bridge_list_scriptlets() -> Result<Vec<ScriptletRow>, AhkError> {
    let text = bridge_get_text("/scriptlets")?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|e| AhkError::Bridge(format!("parse /scriptlets: {e}")))?;
    let raw = parse_scriptlets_value(value)?;
    let rows = raw
        .into_iter()
        .map(|r| ScriptletRow {
            id: r.id,
            name: r.name,
            description: r.description,
            category: if r.category.is_empty() {
                "utilities".to_string()
            } else {
                r.category
            },
            hotkeys: String::new(),
            running: r.running,
            enabled: r.enabled,
        })
        .collect();
    Ok(rows)
}

pub fn bridge_run(script_id: &str) -> Result<String, AhkError> {
    let id = script_id.trim().trim_end_matches(".ahk");
    if id.is_empty() {
        return Err(AhkError::Input("script id required".into()));
    }
    bridge_get_text(&format!("/run/{id}.ahk"))
}

pub fn bridge_stop(script_id: &str) -> Result<String, AhkError> {
    let id = script_id.trim().trim_end_matches(".ahk");
    if id.is_empty() {
        return Err(AhkError::Input("script id required".into()));
    }
    bridge_get_text(&format!("/stop/{id}.ahk"))
}

pub fn find_ahk_exe() -> Result<std::path::PathBuf, AhkError> {
    for key in ["AUTOHOTKEY_EXE", "AHK_PATH"] {
        if let Ok(raw) = std::env::var(key) {
            let path = std::path::PathBuf::from(raw.trim());
            if path.is_file() {
                return Ok(path);
            }
        }
    }
    let program_files = std::env::var_os("ProgramFiles")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Program Files"));
    let candidates = [
        program_files
            .join("AutoHotkey")
            .join("v2")
            .join("AutoHotkey64.exe"),
        program_files
            .join("AutoHotkey")
            .join("v2")
            .join("AutoHotkey32.exe"),
    ];
    for path in candidates {
        if path.is_file() {
            return Ok(path);
        }
    }
    Err(AhkError::Bridge(
        "AutoHotkey64.exe not found (set AUTOHOTKEY_EXE)".into(),
    ))
}

/// Start `ScriptletCOMBridge.ahk` and poll `/status` (Run path only; never on Quit).
pub fn ensure_bridge(depot: &Path) -> Result<(), AhkError> {
    if bridge_status_ok() {
        return Ok(());
    }
    let bridge_ahk = depot.join("ScriptletCOMBridge.ahk");
    if !bridge_ahk.is_file() {
        return Err(AhkError::Bridge(format!(
            "running scripts still needs the bridge from autohotkey-tools, and {} is missing",
            bridge_ahk.display()
        )));
    }
    let ahk = find_ahk_exe()?;
    std::process::Command::new(&ahk)
        .arg(&bridge_ahk)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| AhkError::Bridge(format!("start bridge: {e}")))?;
    for _ in 0..60 {
        thread::sleep(Duration::from_millis(500));
        if bridge_status_ok() {
            return Ok(());
        }
    }
    Err(AhkError::Bridge(
        "bridge did not answer /status after start".into(),
    ))
}

pub fn list_scriptlets(depot: &Path) -> Result<(Vec<ScriptletRow>, ListSource), AhkError> {
    if bridge_status_ok() {
        let rows = bridge_list_scriptlets()?;
        let enriched = catalog::enrich_rows(rows, depot)?;
        return Ok((enriched, ListSource::Bridge));
    }
    let rows = catalog::catalog_from_depot(depot)?;
    Ok((rows, ListSource::Depot))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListSource {
    Bridge,
    Depot,
}
