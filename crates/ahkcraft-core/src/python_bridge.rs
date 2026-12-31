//! Delegate generate/help to sibling `autohotkey-mcp` via `uv run python`.

use crate::AhkError;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn find_autohotkey_mcp_root() -> Option<PathBuf> {
    if let Ok(raw) = std::env::var("AUTOHOTKEY_MCP_ROOT") {
        let path = PathBuf::from(raw.trim());
        if path.join("pyproject.toml").is_file() {
            return Some(path);
        }
    }
    let sibling = repo_root()?.parent()?.join("autohotkey-mcp");
    sibling.join("pyproject.toml").is_file().then_some(sibling)
}

fn repo_root() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .and_then(|mut dir| {
            loop {
                if dir.join("scripts").join("ahk-generate-bridge.py").is_file() {
                    return Some(dir);
                }
                if !dir.pop() {
                    break;
                }
            }
            None
        })
}

fn bridge_script(name: &str) -> Result<PathBuf, AhkError> {
    let root = repo_root().ok_or_else(|| {
        AhkError::Input("could not locate ahkcraft scripts/ for python bridge".into())
    })?;
    let path = root.join("scripts").join(name);
    if path.is_file() {
        Ok(path)
    } else {
        Err(AhkError::Input(format!("missing {}", path.display())))
    }
}

pub fn run_python_bridge(script_name: &str, args: &[&str]) -> Result<String, AhkError> {
    let mcp_root = find_autohotkey_mcp_root().ok_or_else(|| {
        AhkError::Input("autohotkey-mcp not found (set AUTOHOTKEY_MCP_ROOT)".into())
    })?;
    let script = bridge_script(script_name)?;
    let script_arg = script.to_string_lossy().into_owned();
    let output = Command::new("uv")
        .arg("run")
        .arg("python")
        .arg(&script_arg)
        .args(args)
        .env("AUTOHOTKEY_SCRIPT_DEPOT", crate::resolve_depot()?)
        .env("AUTOHOTKEY_MCP_ROOT", &mcp_root)
        .current_dir(&mcp_root)
        .output()
        .map_err(|e| AhkError::Input(format!("uv run python bridge: {e}")))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if stdout.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AhkError::Input(if stderr.is_empty() {
            format!("{script_name} bridge produced no output")
        } else {
            stderr
        }));
    }
    Ok(stdout)
}
