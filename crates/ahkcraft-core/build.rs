//! Lists the files of `library/` that are built into the program.
//!
//! Scripts write logs, settings and drafts next to themselves, so only known kinds go in.

use std::collections::HashSet;
use std::env;
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SKIP_DIRS: &[&str] = &["logs", "mcp_projects", "config_backups"];

fn main() -> Result<(), Box<dyn Error>> {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("../../library");
    println!("cargo:rerun-if-changed=../../library");
    println!("cargo:rerun-if-changed=build.rs");

    let mut files = Vec::new();
    collect(&root, "", &mut files)?;
    files.sort();
    if let Some(tracked) = tracked(&root) {
        files.retain(|(name, _)| {
            let known = tracked.contains(name);
            if !known {
                println!("cargo:warning=library/{name} is not in git, so it is not built in");
            }
            known
        });
    }
    let mut out = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for (name, path) in &files {
        writeln!(out, "    ({name:?}, include_bytes!({path:?})),")?;
    }
    out.push_str("];\n");
    fs::write(
        PathBuf::from(env::var("OUT_DIR")?).join("library_files.rs"),
        out,
    )?;
    Ok(())
}

/// The files git knows, so that something a script saved here never ships by accident.
/// `None` for a source tree without git: that one holds only what was packed into it.
fn tracked(root: &Path) -> Option<HashSet<String>> {
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .ok()?;
    let names = String::from_utf8(out.stdout).ok()?;
    let names: HashSet<String> = names
        .split('\0')
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .collect();
    (out.status.success() && !names.is_empty()).then_some(names)
}

fn collect(
    dir: &Path,
    prefix: &str,
    files: &mut Vec<(String, PathBuf)>,
) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let name = format!("{prefix}{file_name}");
        if path.is_dir() {
            if !SKIP_DIRS.contains(&file_name) {
                collect(&path, &format!("{name}/"), files)?;
            }
        } else if belongs(&name) {
            files.push((name, path));
        }
    }
    Ok(())
}

fn belongs(name: &str) -> bool {
    let draft = name.starts_with("scriptlets/ai_generated/") && name.ends_with(".ahk");
    !draft
        && (name.ends_with(".ahk") || name.ends_with(".md") || name == "scriptlets/metadata.json")
}
