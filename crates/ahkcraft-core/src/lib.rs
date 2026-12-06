//! Depot and bridge facts for AhkCraft.
//! The scripts stay AutoHotkey. This crate does not run them.
#![forbid(unsafe_code)]

use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const BRIDGE_ADDR: &str = "127.0.0.1:10764";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Status,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub bridge_up: bool,
    pub script_count: usize,
    pub depot: String,
}

/// Walk from the process and from `AHKCRAFT_DEPOT` to the tools repo.
pub fn find_depot() -> Option<PathBuf> {
    if let Ok(raw) = std::env::var("AHKCRAFT_DEPOT") {
        let path = PathBuf::from(raw);
        if path.join("scriptlets").is_dir() {
            return Some(path);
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
    for start in starts {
        let mut dir = start;
        loop {
            let candidate = dir.join("autohotkey-tools");
            if candidate.join("scriptlets").is_dir() {
                return Some(candidate);
            }
            if !dir.pop() {
                break;
            }
        }
    }
    None
}

pub fn script_count(depot: &Path) -> usize {
    let dir = depot.join("scriptlets");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("ahk"))
        .count()
}

pub fn bridge_up() -> bool {
    let Ok(addr) = BRIDGE_ADDR.parse::<SocketAddr>() else {
        return false;
    };
    TcpStream::connect_timeout(&addr, Duration::from_millis(400)).is_ok()
}

pub fn dispatch(command: Command) -> Report {
    dispatch_at(command, find_depot().as_deref(), bridge_up())
}

pub fn dispatch_at(command: Command, depot: Option<&Path>, bridge_up: bool) -> Report {
    match command {
        Command::Status => {
            let script_count = depot.map(script_count).unwrap_or(0);
            let depot_text = depot
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "(depot not found)".to_string());
            Report {
                bridge_up,
                script_count,
                depot: depot_text,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{dispatch_at, script_count, Command};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn counts_ahk_files_in_a_temp_depot() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("ahkcraft-depot-{stamp}"));
        let scripts = root.join("scriptlets");
        fs::create_dir_all(&scripts).ok();
        fs::write(scripts.join("one.ahk"), "; one").ok();
        fs::write(scripts.join("note.txt"), "no").ok();
        assert_eq!(script_count(&root), 1);
        let report = dispatch_at(Command::Status, Some(&root), false);
        assert_eq!(report.script_count, 1);
        assert!(!report.bridge_up);
        fs::remove_dir_all(&root).ok();
    }
}
