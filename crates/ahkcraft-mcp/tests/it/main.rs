//! The bridge as its own process, started and stopped from the command line, on a free port.

use std::error::Error;
use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

struct Setup {
    port: u16,
    depot: PathBuf,
}

impl Setup {
    fn new(name: &str) -> Result<Self, Box<dyn Error>> {
        // A folder with a space and an apostrophe: the start must not trip over quoting.
        let depot =
            std::env::temp_dir().join(format!("ahkcraft {name}'s test {}", std::process::id()));
        let library = depot.join("library");
        for dir in [library.join("scriptlets"), depot.join("other/scriptlets")] {
            fs::create_dir_all(&dir)?;
            fs::write(dir.join("demo.ahk"), "")?;
        }
        fs::create_dir_all(depot.join("home"))?;
        let port = TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
        Ok(Self { port, depot })
    }

    fn cli(&self, args: &[&str]) -> std::io::Result<Output> {
        self.command(args).output()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ahkcraft-mcp"));
        command
            .args(args)
            // A relative path: the bridge runs in another folder and must still find it.
            .current_dir(&self.depot)
            .env("AHKCRAFT_DEPOT", "library")
            // The bridge runs from a copy in the user's folder.
            .env("USERPROFILE", self.depot.join("home"))
            .env("HOME", self.depot.join("home"))
            .env(
                "AHKCRAFT_BRIDGE_URL",
                format!("http://127.0.0.1:{}", self.port),
            )
            .env_remove("AUTOHOTKEY_BRIDGE_URL");
        command
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        self.cli(&["bridge", "stop"]).ok();
        fs::remove_dir_all(&self.depot).ok();
    }
}

fn text(output: &Output) -> String {
    let mut all = String::from_utf8_lossy(&output.stdout).into_owned();
    all.push_str(&String::from_utf8_lossy(&output.stderr));
    all
}

/// The bridge outlives the command that started it, does not keep that command's caller
/// waiting, and is a new process after a restart.
#[test]
fn bridge_outlives_the_command_that_started_it() -> Result<(), Box<dyn Error>> {
    let setup = Setup::new("start")?;
    // `output` returns only when every holder of the output pipe has let go of it.
    let start = setup.cli(&["bridge", "start"])?;
    assert!(start.status.success(), "{}", text(&start));

    let status = text(&setup.cli(&["status"])?);
    assert!(status.contains("bridge=up"), "{status}");
    let list = text(&setup.cli(&["list"])?);
    assert!(list.contains("source=bridge count=1"), "{list}");

    // No name reaches another address of the bridge.
    let odd = setup.cli(&["run", "../exit?"])?;
    assert!(!odd.status.success(), "{}", text(&odd));
    // A client with another library does not get its scripts mixed up with ours.
    let other = setup
        .command(&["run", "demo"])
        .env("AHKCRAFT_DEPOT", "other")
        .output()?;
    assert!(!other.status.success());
    assert!(text(&other).contains("bridge stop"), "{}", text(&other));

    let url = |path: &str| format!("http://127.0.0.1:{}{path}", setup.port);
    let pid = || -> Option<serde_json::Value> {
        let info: serde_json::Value = ureq::get(&url("/api/status"))
            .call()
            .ok()?
            .into_json()
            .ok()?;
        info.get("pid").cloned()
    };
    // The program file stays free for an update.
    let copies = fs::read_dir(setup.depot.join("home/AhkCraft/bridge"))?.count();
    assert_eq!(copies, 1);
    let first = pid().ok_or("no process number")?;
    ureq::get(&url("/restart")).call()?;
    let deadline = Instant::now() + Duration::from_secs(20);
    while pid().is_none_or(|now| now == first) {
        assert!(Instant::now() < deadline, "no new bridge after /restart");
        std::thread::sleep(Duration::from_millis(100));
    }

    let stop = setup.cli(&["bridge", "stop"])?;
    assert!(stop.status.success(), "{}", text(&stop));
    let status = text(&setup.cli(&["status"])?);
    assert!(status.contains("bridge=down"), "{status}");
    Ok(())
}

/// Something else on the port: the command says so and does not touch it.
#[test]
fn a_foreign_program_on_the_port_is_reported() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new("taken")?;
    let holder = TcpListener::bind(("127.0.0.1", 0))?;
    setup.port = holder.local_addr()?.port();
    let start = setup.cli(&["bridge", "start"])?;
    assert!(!start.status.success());
    if cfg!(windows) {
        let holder_is_named = text(&start).contains(&format!("process {}", std::process::id()));
        assert!(holder_is_named, "{}", text(&start));
    }
    std::net::TcpStream::connect(("127.0.0.1", setup.port))?;
    Ok(())
}
