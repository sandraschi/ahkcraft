//! The script library built into the program, and its copy in the user's folder.
//!
//! An update replaces only files the user has not touched. A list next to the files records
//! the content hashes the program shipped for each of them.

use crate::AhkError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

include!(concat!(env!("OUT_DIR"), "/library_files.rs"));

const MANIFEST: &str = ".ahkcraft-library.json";

/// What an update did to the user's copy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub added: Vec<String>,
    pub updated: Vec<String>,
    /// Changed by the user, so left alone although the program has another version.
    pub kept: Vec<String>,
    /// Deleted by the user, so not written again.
    pub deleted: Vec<String>,
    /// Could not be read or written, with the reason. The other files are not affected.
    pub failed: Vec<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Entry {
    /// Hashes of every version shipped so far. A file with one of these is untouched.
    shipped: Vec<String>,
    /// The file was on disk once, so if it is missing now, the user deleted it.
    written: bool,
}

type Manifest = BTreeMap<String, Entry>;

static USER_LIBRARY: OnceLock<(PathBuf, SyncReport)> = OnceLock::new();
static SYNC: Mutex<()> = Mutex::new(());
static READ_ONLY: AtomicBool = AtomicBool::new(false);

/// Keep this process from unpacking or updating the user's copy. For the MCP server, which
/// must not write outside the write root it was given.
pub fn never_unpack() {
    READ_ONLY.store(true, Ordering::Relaxed);
}

pub(crate) fn user_library_dir() -> Result<PathBuf, AhkError> {
    // Not %LOCALAPPDATA%: a server started by a packaged desktop app can get a
    // private copy of that folder, and would then see other scripts than the window.
    let home = std::env::home_dir()
        .ok_or_else(|| AhkError::Depot("no user folder for the script library".into()))?;
    Ok(home.join("AhkCraft").join("library"))
}

/// Unpack or update the user's copy if all of it lies inside `write_root`. The MCP server calls
/// this before `never_unpack`: on a new PC its folder does not exist yet.
pub fn unpack_inside(write_root: &Path) -> Result<(), AhkError> {
    let dir = user_library_dir()?;
    let leads_out = |root: &Path| {
        dir.join("scriptlets")
            .canonicalize()
            .is_ok_and(|real| !real.starts_with(root))
    };
    if write_root.is_absolute()
        && dir.starts_with(write_root)
        && !write_root.canonicalize().is_ok_and(|root| leads_out(&root))
    {
        user_library()?;
    }
    Ok(())
}

/// The library in the user's folder, brought up to date once per run.
pub fn user_library() -> Result<PathBuf, AhkError> {
    let _guard = SYNC.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((dir, _)) = USER_LIBRARY.get() {
        return Ok(dir.clone());
    }
    let dir = user_library_dir()?;
    let unpacked = || dir.join("scriptlets").is_dir();
    if READ_ONLY.load(Ordering::Relaxed) {
        return if unpacked() {
            Ok(dir)
        } else {
            Err(AhkError::Depot(
                "the script library is not unpacked yet; run `ahkcraft-mcp library` once".into(),
            ))
        };
    }
    let report = sync(&dir, FILES);
    if !unpacked() {
        let reason = report.failed.first().cloned().unwrap_or_default();
        return Err(AhkError::Depot(format!("script library: {reason}")));
    }
    USER_LIBRARY.set((dir.clone(), report)).ok();
    Ok(dir)
}

/// The report of this run, if the library in the user's folder is in use.
pub fn library_report() -> Option<&'static SyncReport> {
    USER_LIBRARY.get().map(|(_, report)| report)
}

/// Write `files` to `dir`, leaving files the user changed or deleted as they are.
pub fn sync(dir: &Path, files: &[(&str, &[u8])]) -> SyncReport {
    let mut report = SyncReport::default();
    let manifest_path = dir.join(MANIFEST);
    let mut manifest = match read_manifest(&manifest_path, dir, files) {
        Ok(manifest) => manifest,
        Err(e) => {
            report.failed.push(e);
            return report;
        }
    };
    // The new hashes are on record before any file changes. If the program dies halfway, the
    // files it already replaced still count as untouched at the next update.
    for (name, content) in files {
        let entry = manifest.entry((*name).to_string()).or_default();
        let new = hash(content);
        if !entry.shipped.contains(&new) {
            entry.shipped.push(new);
        }
    }
    if let Err(e) = write_manifest(&manifest_path, &manifest) {
        report.failed.push(e);
        return report;
    }
    for (name, content) in files {
        let entry = manifest.entry((*name).to_string()).or_default();
        if let Err(e) = sync_file(&dir.join(name), name, content, entry, &mut report) {
            report.failed.push(e);
        }
    }
    if let Err(e) = write_manifest(&manifest_path, &manifest) {
        report.failed.push(e);
    }
    report
}

fn sync_file(
    path: &Path,
    name: &str,
    content: &[u8],
    entry: &mut Entry,
    report: &mut SyncReport,
) -> Result<(), String> {
    let on_disk = match std::fs::read(path) {
        Ok(bytes) => Some(hash(&bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(problem("read", path, &e)),
    };
    let list = match on_disk {
        Some(disk) if disk == hash(content) => {
            entry.written = true;
            return Ok(());
        }
        Some(disk) if entry.shipped.contains(&disk) => {
            write_file(path, content)?;
            entry.written = true;
            &mut report.updated
        }
        Some(_) => &mut report.kept,
        None if entry.written => &mut report.deleted,
        None => {
            write_file(path, content)?;
            entry.written = true;
            &mut report.added
        }
    };
    list.push(name.to_string());
    Ok(())
}

/// Without a list this is a first unpack. With a damaged one nobody can tell who changed or
/// deleted what, so every file counts as the user's: none is replaced or brought back.
fn read_manifest(path: &Path, dir: &Path, files: &[(&str, &[u8])]) -> Result<Manifest, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Manifest::new()),
        Err(e) => return Err(problem("read", path, &e)),
    };
    Ok(serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let written = dir.join("scriptlets").is_dir();
        files
            .iter()
            .map(|(name, _)| {
                let shipped = Vec::new();
                ((*name).to_string(), Entry { shipped, written })
            })
            .collect()
    }))
}

fn write_manifest(path: &Path, manifest: &Manifest) -> Result<(), String> {
    let text =
        serde_json::to_vec_pretty(manifest).map_err(|e| format!("encode {MANIFEST}: {e}"))?;
    if std::fs::read(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    write_file(path, &text)
}

/// Write beside the target and rename, so a crash never leaves half a script behind.
fn write_file(path: &Path, content: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| problem("create", parent, &e))?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    std::fs::write(&temp, content)
        .and_then(|()| std::fs::rename(&temp, path))
        .map_err(|e| {
            std::fs::remove_file(&temp).ok();
            problem("write", path, &e)
        })
}

fn problem(what: &str, path: &Path, e: &std::io::Error) -> String {
    format!("{what} {}: {e}", path.display())
}

/// 64-bit FNV-1a. Tells an edited file from an untouched one; it is no protection.
fn hash(content: &[u8]) -> String {
    let h = content.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{h:016x}")
}
