//! Starting the bridge as a process of its own, without a console window.

use crate::{bridge_port, bridge_server, resolve_depot, AhkError};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// The argument both programs understand as "be the bridge".
pub const SERVE_FLAG: &str = "--bridge-serve";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
pub fn no_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn no_window(_command: &mut Command) {}

/// Names of the copies the bridge runs from.
const COPY_PREFIX: &str = "ahkcraft-bridge-";
/// The program this process was copied from, if it is such a copy.
static ORIGIN: OnceLock<PathBuf> = OnceLock::new();

/// Be the bridge, as `start_bridge` asked for it on the command line.
pub fn serve(args: &[String]) -> Result<(), AhkError> {
    let value = |name: &str| args.iter().skip_while(|arg| *arg != name).nth(1);
    let port = match value("--port") {
        Some(text) => text
            .parse()
            .map_err(|_| AhkError::Input(format!("not a port: {text}")))?,
        None => bridge_port()?,
    };
    let depot = value("--library").map_or_else(resolve_depot, |path| Ok(path.into()))?;
    if let Some(origin) = value("--origin") {
        ORIGIN.set(origin.into()).ok();
    }
    bridge_server::serve(port, &depot)
}

/// The installed program: this one, or for a bridge the one it was copied from.
fn program() -> Result<PathBuf, AhkError> {
    if let Some(origin) = ORIGIN.get().filter(|origin| origin.is_file()) {
        return Ok(origin.clone());
    }
    std::env::current_exe().map_err(|e| AhkError::Bridge(format!("own program path: {e}")))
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
        // A new one may belong to a program that is about to start it.
        let is_new = old
            .metadata()
            .and_then(|info| info.created())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age.as_secs() < 60));
        if !is_new && old.file_name().to_string_lossy().starts_with(COPY_PREFIX) {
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

/// A path as one argument of a Windows command line. It cannot contain a quote, but a backslash
/// at its end would take the closing quote with it.
#[cfg(any(windows, test))]
fn quoted(path: &Path) -> Result<String, AhkError> {
    let text = path
        .to_str()
        .ok_or_else(|| AhkError::Bridge(format!("unusual characters in {}", path.display())))?;
    let name = text.trim_end_matches('\\');
    let slashes = text.len() - name.len();
    Ok(format!("\"{name}{}\"", "\\".repeat(2 * slashes)))
}

/// Start this program again as the bridge.
///
/// `std::process` would hand down the open pipes of this process: whoever reads our output would
/// then wait until the bridge ends. `winsafe` can start a process without them. Its parameter for
/// environment variables must stay empty: version 0.0.29 frees them before the call.
#[cfg(windows)]
pub fn start_bridge(depot: &Path, port: u16) -> Result<(), AhkError> {
    use winsafe::{co::CREATE, CreateProcess, STARTUPINFO};
    let (exe, origin) = bridge_program()?;
    let line = format!(
        "{} {SERVE_FLAG} --port {port} --library {} --origin {}",
        quoted(&exe)?,
        quoted(depot)?,
        quoted(&origin)?
    );
    // Not in the caller's folder, which could then not be moved or removed.
    let folder = exe.parent().and_then(Path::to_str);
    let start = |flags| {
        CreateProcess(
            exe.to_str(),
            Some(&line),
            None,
            None,
            false,
            flags,
            &[],
            folder,
            &mut STARTUPINFO::default(),
        )
    };
    // Outside the caller's job, so that closing the caller does not end the bridge. A job may
    // forbid leaving it; then inside is the best there is.
    start(CREATE::NO_WINDOW | CREATE::BREAKAWAY_FROM_JOB)
        .or_else(|_| start(CREATE::NO_WINDOW))
        .map(drop)
        .map_err(|e| AhkError::Bridge(format!("start bridge: {e}")))
}

#[cfg(not(windows))]
pub fn start_bridge(depot: &Path, port: u16) -> Result<(), AhkError> {
    use std::process::Stdio;
    let (exe, origin) = bridge_program()?;
    Command::new(exe)
        .args([SERVE_FLAG, "--port", &port.to_string(), "--library"])
        .arg(depot)
        .arg("--origin")
        .arg(origin)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| AhkError::Bridge(format!("start bridge: {e}")))
}

#[cfg(test)]
mod tests {
    use super::quoted;
    use std::path::Path;

    #[test]
    fn a_backslash_at_the_end_does_not_eat_the_quote() -> Result<(), crate::AhkError> {
        assert_eq!(quoted(Path::new(r"C:\my scripts"))?, r#""C:\my scripts""#);
        assert_eq!(quoted(Path::new(r"D:\"))?, r#""D:\\""#);
        Ok(())
    }
}
