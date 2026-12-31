//! Running AutoHotkey scripts: which ones there are, and ending one.

use crate::AhkError;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Clone, Debug)]
pub struct RunningScript {
    pub pid: u32,
    /// The script on the command line, absolute, as [`path_key`].
    script: Option<String>,
}

impl RunningScript {
    pub fn runs(&self, script: &Path) -> bool {
        self.script == Some(path_key(script))
    }
}

/// A path as Windows compares it: any slash, any case, no `\\?\` in front.
fn path_key(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\").to_lowercase();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

/// The first argument that is not a switch. What follows it belongs to the script itself.
fn script_argument(command_line: &[OsString]) -> Option<&OsString> {
    let mut args = command_line.iter().skip(1);
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        if text.eq_ignore_ascii_case("/include") {
            args.next();
        } else if !text.starts_with('/') {
            return Some(arg);
        }
    }
    None
}

fn is_autohotkey(name: &str, exe: Option<&Path>, configured: Option<&Path>) -> bool {
    name.to_lowercase().starts_with("autohotkey")
        || matches!((exe, configured), (Some(a), Some(b)) if path_key(a) == path_key(b))
}

fn process_list() -> Result<System, AhkError> {
    System::new().map_err(|e| AhkError::Bridge(format!("read the process list: {e}")))
}

/// Every AutoHotkey process. `ahk_exe` also counts when its file has another name.
/// A process of a higher privilege level hides its command line and matches no script.
pub fn running_scripts(ahk_exe: Option<&Path>) -> Result<Vec<RunningScript>, AhkError> {
    let mut system = process_list()?;
    let names = ProcessRefreshKind::nothing().with_exe(UpdateKind::Always);
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, names);
    let pids: Vec<Pid> = system
        .processes()
        .iter()
        .filter(|(_, p)| p.thread_kind().is_none())
        .filter(|(_, p)| is_autohotkey(&p.name().to_string_lossy(), p.exe(), ahk_exe))
        .map(|(pid, _)| *pid)
        .collect();
    let lines = ProcessRefreshKind::nothing()
        .with_cmd(UpdateKind::Always)
        .with_cwd(UpdateKind::Always);
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&pids), true, lines);
    let mut found: Vec<RunningScript> = pids
        .iter()
        .filter_map(|pid| system.process(*pid))
        .map(|process| RunningScript {
            pid: process.pid().as_u32(),
            script: script_argument(process.cmd()).map(|arg| match process.cwd() {
                // `join` keeps an absolute path as it is.
                Some(cwd) => path_key(&cwd.join(arg)),
                None => path_key(Path::new(arg)),
            }),
        })
        .collect();
    found.sort_by_key(|script| script.pid);
    Ok(found)
}

/// End one process and wait until it is gone. False if it is still there after three seconds.
pub fn stop(pid: u32) -> Result<bool, AhkError> {
    let pid = Pid::from_u32(pid);
    let mut system = process_list()?;
    let mut started = None;
    // Windows gives numbers out again, so a process that started at another time is not ours.
    let mut alive = || {
        let only = ProcessesToUpdate::Some(&[pid]);
        system.refresh_processes_specifics(only, true, ProcessRefreshKind::nothing());
        system
            .process(pid)
            .filter(|p| *started.get_or_insert(p.start_time()) == p.start_time())
            .map(sysinfo::Process::kill)
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    while alive().is_some() {
        if Instant::now() > deadline {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(true)
}

/// Who listens on a local TCP port, as "name (process 123)".
pub fn port_holder(port: u16) -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let root = std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from);
    let mut command = std::process::Command::new(root.join("System32").join("netstat.exe"));
    command.args(["-ano", "-p", "TCP"]);
    crate::detached::no_window(&mut command);
    let output = command.output().ok()?;
    let pid = listener_pid(&String::from_utf8_lossy(&output.stdout), port)?;
    let mut system = process_list().ok()?;
    let only = Pid::from_u32(pid);
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[only]),
        true,
        ProcessRefreshKind::nothing(),
    );
    let name = system
        .process(only)
        .map_or_else(|| "unknown".into(), |p| p.name().to_string_lossy());
    Some(format!("{name} (process {pid})"))
}

/// The state column is in the language of Windows, so a listener is told by its empty peer.
fn listener_pid(netstat: &str, port: u16) -> Option<u32> {
    let local = [format!("127.0.0.1:{port}"), format!("0.0.0.0:{port}")];
    netstat.lines().find_map(|line| {
        let columns: Vec<&str> = line.split_whitespace().collect();
        let listens = columns.len() >= 5
            && local.iter().any(|l| l == columns[1])
            && columns[2] == "0.0.0.0:0";
        listens.then(|| columns.last()?.parse().ok()).flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::{listener_pid, script_argument};
    use std::ffi::OsString;

    #[test]
    fn switches_and_later_arguments_are_not_the_script() {
        let script = |line: &[&str]| -> Option<String> {
            let line: Vec<OsString> = line.iter().map(OsString::from).collect();
            script_argument(&line).map(|arg| arg.to_string_lossy().into_owned())
        };
        assert_eq!(
            script(&["ahk", "/force", "/include", "x.ahk", "a.ahk", "b.ahk"]).as_deref(),
            Some("a.ahk")
        );
        assert_eq!(script(&["ahk"]), None);
    }

    #[test]
    fn listener_is_found_in_german_output_too() {
        let text = "  TCP    127.0.0.1:107       127.0.0.1:5000   HERGESTELLT  11\n  \
                    TCP    127.0.0.1:1070      0.0.0.0:0        ABH\u{fffd}REN      22\n  \
                    TCP    127.0.0.1:107       0.0.0.0:0        ABH\u{fffd}REN      33\n";
        assert_eq!(listener_pid(text, 107), Some(33));
        assert_eq!(listener_pid(text, 5000), None);
    }
}
