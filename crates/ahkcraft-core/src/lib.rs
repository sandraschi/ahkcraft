//! Script library and bridge for AhkCraft. The scripts stay AutoHotkey.
#![forbid(unsafe_code)]

mod bridge;
pub mod bridge_server;
mod builder;
mod catalog;
mod detached;
mod generate;
mod header;
mod help;
pub mod library;
mod lint;
mod lint_engine;
mod ops;
mod processes;
mod promote;
mod tools;

use std::fmt;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub use bridge::{
    bridge_base_url, bridge_port, bridge_status_ok, ensure_bridge, find_ahk_exe, stop_bridge,
    ListSource,
};
pub use builder::{keys_in_use, known_programs, Keys, WINDOW_PARTS};
pub use catalog::{catalog_from_depot, scriptlet_path, ScriptletRow};
pub use detached::{serve as serve_bridge, SERVE_FLAG};
pub use lint::{lint_editor_buffer, lint_scriptlet, lint_scriptlets_tree, lint_source_text};
pub use lint::{LintFinding, LintReport};
pub use ops::{ahk_dev_ops, scriptlet_ops, AutomationRoots};
pub use tools::{call_tool, reads_only, tools_schema};

pub const BRIDGE_ADDR: &str = "127.0.0.1:10764";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AhkError {
    Depot(String),
    Bridge(String),
    Input(String),
    Lint(String),
}

impl fmt::Display for AhkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Depot(m) => write!(f, "depot: {m}"),
            Self::Bridge(m) => write!(f, "bridge: {m}"),
            Self::Input(m) => write!(f, "input: {m}"),
            Self::Lint(m) => write!(f, "lint: {m}"),
        }
    }
}

impl std::error::Error for AhkError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Status,
    List,
    Run,
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub bridge_up: bool,
    pub script_count: usize,
    pub depot: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DispatchResult {
    Status(Report),
    List {
        scriptlets: Vec<ScriptletRow>,
        source: ListSource,
    },
    Action {
        ok: bool,
        message: String,
    },
}

pub fn find_depot() -> Option<PathBuf> {
    resolve_depot().ok()
}

/// The script library in use: `AHKCRAFT_DEPOT` (an error if it is no library), else `library/` of a source checkout, else the
/// built-in library, unpacked to the user's folder.
pub fn resolve_depot() -> Result<PathBuf, AhkError> {
    if let Ok(raw) = std::env::var("AHKCRAFT_DEPOT") {
        let path = PathBuf::from(raw);
        if path.join("scriptlets").is_dir() {
            // The bridge and the scripts run in other folders than we do.
            return std::path::absolute(&path)
                .map_err(|e| AhkError::Depot(format!("{}: {e}", path.display())));
        }
        // The usual place may just not be unpacked yet.
        if !path.as_os_str().is_empty() && path != library::user_library_dir()? {
            return Err(AhkError::Depot(format!(
                "{} has no folder named scriptlets; put your scripts into one there",
                path.display()
            )));
        }
    }
    let mut starts = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            starts.push(parent.to_path_buf());
        }
    }
    let checkout = starts
        .iter()
        .flat_map(|start| start.ancestors())
        .filter(|dir| dir.join("crates").join("ahkcraft-core").is_dir())
        .map(|dir| dir.join("library"))
        .find(|dir| dir.join("scriptlets").is_dir());
    if let Some(path) = checkout {
        return Ok(path);
    }
    library::user_library()
}

pub fn script_count(depot: &Path) -> usize {
    catalog::scan_depot_scriptlets(depot)
        .map(|v| v.len())
        .unwrap_or(0)
}

pub fn bridge_socket_up() -> bool {
    let Ok(addr) = BRIDGE_ADDR.parse::<SocketAddr>() else {
        return false;
    };
    TcpStream::connect_timeout(&addr, Duration::from_millis(400)).is_ok()
}

pub fn dispatch(command: Command) -> Result<DispatchResult, AhkError> {
    let depot = resolve_depot()?;
    dispatch_with_depot(command, &depot)
}

pub fn dispatch_with_depot(command: Command, depot: &Path) -> Result<DispatchResult, AhkError> {
    match command {
        Command::Status => Ok(DispatchResult::Status(status_report(Some(depot)))),
        Command::List => {
            let (scriptlets, source) = bridge::list_scriptlets(depot)?;
            Ok(DispatchResult::List { scriptlets, source })
        }
        Command::Run => Err(AhkError::Input(
            "use dispatch_run(script_id) for Run".into(),
        )),
        Command::Stop => Err(AhkError::Input(
            "use dispatch_stop(script_id) for Stop".into(),
        )),
    }
}

pub fn dispatch_run(script_id: &str) -> Result<DispatchResult, AhkError> {
    let depot = resolve_depot()?;
    bridge::ensure_bridge(&depot)?;
    let message = bridge::bridge_run(script_id)?;
    let ok = message.contains("SUCCESS");
    Ok(DispatchResult::Action { ok, message })
}

pub fn dispatch_stop(script_id: &str) -> Result<DispatchResult, AhkError> {
    let depot = resolve_depot()?;
    bridge::ensure_bridge(&depot)?;
    let message = bridge::bridge_stop(script_id)?;
    let ok = message.contains("SUCCESS") || message.contains("INFO:");
    Ok(DispatchResult::Action { ok, message })
}

pub fn status_report(depot: Option<&Path>) -> Report {
    let bridge_up = bridge_status_ok();
    let (script_count, depot_text) = match depot {
        Some(path) => (script_count(path), path.display().to_string()),
        None => (0, "(depot not found)".to_string()),
    };
    Report {
        bridge_up,
        script_count,
        depot: depot_text,
    }
}

#[cfg(test)]
mod tests {
    use super::{catalog, status_report};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn depot_catalog_lists_scriptlets() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("ahkcraft-list-{stamp}"));
        let scripts = root.join("scriptlets");
        fs::create_dir_all(&scripts).ok();
        fs::write(scripts.join("alpha.ahk"), ";").ok();
        let report = status_report(Some(&root));
        assert_eq!(report.script_count, 1);
        let rows = catalog::catalog_from_depot(&root).ok();
        let Some(scriptlets) = rows else {
            return;
        };
        assert_eq!(scriptlets.len(), 1);
        assert_eq!(scriptlets[0].id, "alpha");
        fs::remove_dir_all(&root).ok();
    }
}
