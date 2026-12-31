//! Starting the bridge as a process of its own, without a console window.

use crate::AhkError;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The argument both programs understand as "be the bridge".
pub const SERVE_FLAG: &str = "--bridge-serve";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

#[cfg(windows)]
pub fn no_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn no_window(_command: &mut Command) {}

/// Names of the copies the bridge runs from.
const COPY_PREFIX: &str = "ahkcraft-bridge-";
/// Tells such a copy which program it was made from.
const ORIGIN_VAR: &str = "AHKCRAFT_BRIDGE_ORIGIN";

/// The installed program: this one, or for a bridge the one it was copied from.
fn program() -> Result<PathBuf, AhkError> {
    let own =
        std::env::current_exe().map_err(|e| AhkError::Bridge(format!("own program path: {e}")))?;
    let is_copy = own
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with(COPY_PREFIX));
    Ok(std::env::var_os(ORIGIN_VAR)
        .map(PathBuf::from)
        .filter(|origin| is_copy && origin.is_file())
        .unwrap_or(own))
}

/// A copy of `program` in `folder`, for the bridge to run from. A running program cannot be
/// replaced, so without the copy the bridge would block every update and build, and a check for
/// a running window would take the bridge for one. Copies of older versions are removed.
fn copy_for_bridge(program: &Path, folder: &Path) -> std::io::Result<PathBuf> {
    let info = program.metadata()?;
    let mut hasher = DefaultHasher::new();
    (program, info.len(), info.modified()?).hash(&mut hasher);
    let copy = folder.join(format!(
        "{COPY_PREFIX}{:016x}{}",
        hasher.finish(),
        std::env::consts::EXE_SUFFIX
    ));
    if copy.is_file() {
        return Ok(copy);
    }
    std::fs::create_dir_all(folder)?;
    for old in std::fs::read_dir(folder)?.flatten() {
        if old.file_name().to_string_lossy().starts_with(COPY_PREFIX) {
            // One that still runs cannot be removed and goes next time.
            std::fs::remove_file(old.path()).ok();
        }
    }
    let part = folder.join(format!("part-{}", std::process::id()));
    std::fs::copy(program, &part)?;
    let placed = std::fs::rename(&part, &copy);
    if placed.is_err() {
        std::fs::remove_file(&part).ok();
        // Someone else may have been faster; then theirs is the same.
        if !copy.is_file() {
            placed?;
        }
    }
    Ok(copy)
}

/// What to run as the bridge, and the program it stands for.
fn bridge_program() -> Result<(PathBuf, PathBuf), AhkError> {
    let origin = program()?;
    let copy = std::env::home_dir()
        .map(|home| home.join("AhkCraft").join("bridge"))
        .and_then(|folder| copy_for_bridge(&origin, &folder).ok());
    // Without a copy the bridge still works, it only holds on to the program file.
    Ok((copy.unwrap_or_else(|| origin.clone()), origin))
}

/// Start this program again as the bridge.
///
/// On Windows it goes through PowerShell's `Start-Process`. A process started directly inherits
/// the open pipes of this one, and Rust has no stable way to prevent that: whoever reads our
/// output would then wait until the bridge ends. All paths travel as variables, because
/// `Start-Process` does not quote arguments and PowerShell has several kinds of quote.
#[cfg(windows)]
pub fn start_bridge(depot: &Path, port: u16) -> Result<(), AhkError> {
    use std::os::windows::process::CommandExt;
    let (exe, origin) = bridge_program()?;
    let script = format!(
        "$ErrorActionPreference = 'Stop'; Start-Process -WindowStyle Hidden \
         -FilePath $env:AHKCRAFT_BRIDGE_EXE -ArgumentList '{SERVE_FLAG}','--port','{port}'"
    );
    let root = std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from);
    let powershell = root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let start = |flags: u32| {
        Command::new(&powershell)
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .env("AHKCRAFT_DEPOT", depot)
            .env("AHKCRAFT_BRIDGE_EXE", &exe)
            .env(ORIGIN_VAR, &origin)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(flags)
            .status()
    };
    // Outside the caller's job, so that closing the caller does not end the bridge. A job may
    // forbid leaving it; then inside is the best there is.
    let status = start(CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB)
        .or_else(|_| start(CREATE_NO_WINDOW))
        .map_err(|e| AhkError::Bridge(format!("start bridge: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(AhkError::Bridge(format!("start bridge: {status}")))
    }
}

#[cfg(not(windows))]
pub fn start_bridge(depot: &Path, port: u16) -> Result<(), AhkError> {
    let (exe, origin) = bridge_program()?;
    Command::new(exe)
        .args([SERVE_FLAG, "--port", &port.to_string()])
        .env("AHKCRAFT_DEPOT", depot)
        .env(ORIGIN_VAR, origin)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| AhkError::Bridge(format!("start bridge: {e}")))
}
