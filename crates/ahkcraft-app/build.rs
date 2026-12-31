//! Facts for Help > About and Help > Licenses: commit, build date, and every crate of
//! `Cargo.lock` that comes from crates.io, with the licence its own `Cargo.toml` declares.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let commit = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=AHKCRAFT_COMMIT={commit}");
    let built = chrono::Utc::now().format("%Y-%m-%d");
    println!("cargo:rustc-env=AHKCRAFT_BUILT={built}");

    let var = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_default());
    let root = var("CARGO_MANIFEST_DIR").join("../..");
    let lock = root.join("Cargo.lock");
    let rows = third_party(&std::fs::read_to_string(&lock).unwrap_or_default());
    if let Err(e) = std::fs::write(var("OUT_DIR").join("third_party.tsv"), rows) {
        println!("cargo:warning=third_party.tsv not written: {e}");
    }
    println!("cargo:rerun-if-changed={}", lock.display());
    // Every commit adds a line to the log; HEAD changes only with the branch.
    let log = root.join(".git/logs/HEAD");
    if log.exists() {
        println!("cargo:rerun-if-changed={}", log.display());
    }
}

/// One line per crate: name, version, licence.
fn third_party(lock: &str) -> String {
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".cargo")))
        .unwrap_or_default();
    let sources: Vec<PathBuf> = std::fs::read_dir(home.join("registry/src"))
        .map(|dirs| dirs.flatten().map(|dir| dir.path()).collect())
        .unwrap_or_default();
    lock.split("[[package]]")
        .filter(|package| package.contains("registry+"))
        .filter_map(|package| {
            let name = value(package, "name")?;
            let version = value(package, "version")?;
            let licence = licence(&sources, &format!("{name}-{version}"));
            Some(format!("{name}\t{version}\t{licence}\n"))
        })
        .collect()
}

fn licence(sources: &[PathBuf], folder: &str) -> String {
    sources
        .iter()
        .find_map(|dir| {
            std::fs::read_to_string(dir.join(Path::new(folder)).join("Cargo.toml")).ok()
        })
        .and_then(|toml| value(&toml, "license").map(str::to_string))
        .unwrap_or_else(|| "see crates.io".into())
}

/// The text of the first line `key = "text"`.
fn value<'a>(toml: &'a str, key: &str) -> Option<&'a str> {
    toml.lines().find_map(|line| {
        let rest = line.strip_prefix(key)?.trim_start().strip_prefix('=')?;
        Some(rest.trim().trim_matches('"'))
    })
}
