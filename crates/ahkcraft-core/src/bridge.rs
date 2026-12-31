//! Client side of the bridge on port 10764: ask it, start it, end it.

use crate::detached::start_bridge;
use crate::processes::{port_holder, running_scripts};
use crate::{catalog, AhkError, ScriptletRow};
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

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

/// Windows tries a closed port again for two seconds; on this PC an open one answers at once.
fn get(url: &str, timeout: Duration) -> ureq::Request {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(300))
        .timeout(timeout)
        .build()
        .get(url)
}

pub fn bridge_status_ok() -> bool {
    let url = full_url("/status");
    let answer = get(&url, Duration::from_secs(3)).call();
    answer.is_ok_and(|r| r.into_string().is_ok_and(|text| text == "Server running"))
}

pub fn bridge_get_text(path: &str) -> Result<String, AhkError> {
    let url = full_url(path);
    let resp = match get(&url, Duration::from_secs(20)).call() {
        Ok(resp) => resp,
        Err(ureq::Error::Status(code, resp)) => {
            let text = resp.into_string().unwrap_or_default();
            return Err(AhkError::Bridge(format!("{text} (HTTP {code})")));
        }
        Err(e) => return Err(AhkError::Bridge(format!("GET {url}: {e}"))),
    };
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

/// A name as one part of an address, so that no name can reach another address.
fn encoded(name: &str) -> String {
    name.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

pub fn bridge_run(script_id: &str) -> Result<String, AhkError> {
    let id = script_id.trim().trim_end_matches(".ahk");
    if id.is_empty() {
        return Err(AhkError::Input("script id required".into()));
    }
    bridge_get_text(&format!("/run/{}.ahk", encoded(id)))
}

pub fn bridge_stop(script_id: &str) -> Result<String, AhkError> {
    let id = script_id.trim().trim_end_matches(".ahk");
    if id.is_empty() {
        return Err(AhkError::Input("script id required".into()));
    }
    bridge_get_text(&format!("/stop/{}.ahk", encoded(id)))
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
    // The installer of AutoHotkey can also install for one user only.
    let for_user = std::env::var_os("LOCALAPPDATA")
        .map(|local| std::path::PathBuf::from(local).join("Programs"));
    for place in std::iter::once(program_files).chain(for_user) {
        for name in ["AutoHotkey64.exe", "AutoHotkey32.exe"] {
            let path = place.join("AutoHotkey").join("v2").join(name);
            if path.is_file() {
                return Ok(path);
            }
        }
    }
    Err(AhkError::Bridge(
        "AutoHotkey64.exe not found (set AUTOHOTKEY_EXE)".into(),
    ))
}

/// The port of the bridge, if its address is on this PC.
pub fn bridge_port() -> Result<u16, AhkError> {
    let base = bridge_base_url();
    ["http://127.0.0.1:", "http://localhost:"]
        .iter()
        .find_map(|start| base.strip_prefix(start)?.parse().ok())
        .ok_or_else(|| AhkError::Bridge(format!("{base} is not a bridge address on this PC")))
}

/// What the running bridge says about itself; the old AutoHotkey bridge says nothing.
fn bridge_info(key: &str) -> Option<String> {
    let info: Value = serde_json::from_str(&bridge_get_text("/api/status").ok()?).ok()?;
    Some(info[key].as_str()?.to_string())
}

/// Is the running bridge from an older version than this program?
fn bridge_is_older() -> bool {
    let numbers = |version: &str| -> Option<Vec<u32>> {
        version.split('.').map(|part| part.parse().ok()).collect()
    };
    let running = bridge_info("version").and_then(|version| numbers(&version));
    running.is_some_and(|running| Some(running) < numbers(env!("CARGO_PKG_VERSION")))
}

/// Refuse a bridge that serves other files than ours: it would run another copy of the script
/// than the one shown and checked here.
fn same_library(depot: &Path) -> Result<(), AhkError> {
    let library = bridge_info("library").map(PathBuf::from);
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let what = match library {
        Some(library) if real(&library) == real(depot) => return Ok(()),
        Some(library) => format!("serves {}, not {}", library.display(), depot.display()),
        None => {
            "is the old ScriptletCOMBridge.ahk, which starts scripts from its own folder".into()
        }
    };
    Err(AhkError::Bridge(format!(
        "the running bridge {what}. End it first: ahkcraft-mcp bridge stop"
    )))
}

/// Start our own bridge if none answers, and wait for it (Run and Stop only; never on Quit).
/// One from before an update is replaced; the scripts it started keep running.
pub fn ensure_bridge(depot: &Path) -> Result<(), AhkError> {
    if bridge_status_ok() {
        same_library(depot)?;
        if !bridge_is_older() {
            return Ok(());
        }
        stop_bridge()?;
    }
    let port = bridge_port()?;
    if let Some(holder) = port_holder(port) {
        // Another of our programs may have started one at this moment.
        if bridge_status_ok() {
            return same_library(depot);
        }
        return Err(AhkError::Bridge(format!(
            "port {port} is taken by {holder}, which is not a bridge"
        )));
    }
    start_bridge(depot, port)?;
    if wait_until(bridge_status_ok) {
        Ok(())
    } else {
        Err(AhkError::Bridge(format!(
            "the bridge did not answer on port {port} after its start; \
             `ahkcraft-mcp bridge serve` shows why"
        )))
    }
}

/// End the bridge. Scripts it started keep running. False if there was none.
pub fn stop_bridge() -> Result<bool, AhkError> {
    if !bridge_status_ok() {
        return Ok(false);
    }
    // The old bridge ends without an answer, so only its silence afterwards counts.
    bridge_get_text("/exit").ok();
    if wait_until(|| !bridge_status_ok()) {
        Ok(true)
    } else {
        Err(AhkError::Bridge("the bridge still answers".into()))
    }
}

fn wait_until(done: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done() {
        if Instant::now() > deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    true
}

pub fn list_scriptlets(depot: &Path) -> Result<(Vec<ScriptletRow>, ListSource), AhkError> {
    if bridge_status_ok() && same_library(depot).is_ok() {
        let rows = bridge_list_scriptlets()?;
        let enriched = catalog::enrich_rows(rows, depot)?;
        return Ok((enriched, ListSource::Bridge));
    }
    let mut rows = catalog::catalog_from_depot(depot)?;
    let files = catalog::scan_paths(depot)?;
    let running = running_scripts(find_ahk_exe().ok().as_deref())?;
    for row in &mut rows {
        let file = files.get(&row.id);
        row.running = file.is_some_and(|path| running.iter().any(|script| script.runs(path)));
    }
    Ok((rows, ListSource::Depot))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListSource {
    Bridge,
    Depot,
}
