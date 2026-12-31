//! The bridge as its own process, started and stopped from the command line, on a free port.

use std::error::Error;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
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

/// Agents reach the scripts inside their folder and nothing outside it.
#[test]
fn agents_stay_inside_their_folder() -> Result<(), Box<dyn Error>> {
    let setup = Setup::new("agent")?;
    fs::write(setup.depot.join("outside.ahk"), "secret")?;
    let script = setup.depot.join("library/scriptlets/demo.ahk");
    fs::write(&script, "old")?;
    let ask_tool =
        |tool: &str, root: &str, arguments: serde_json::Value| -> Result<String, Box<dyn Error>> {
            let roots = [
                "--automation-read-root",
                root,
                "--automation-write-root",
                root,
            ];
            let mut server = setup
                .command(&[&roots[..], &["--mcp"]].concat())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?;
            let call = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments}});
            writeln!(server.stdin.take().ok_or("no input")?, "{call}")?;
            Ok(text(&server.wait_with_output()?))
        };
    let ask = |root: &str, arguments| ask_tool("scriptlet_ops", root, arguments);
    let read = |id: &str| serde_json::json!({"operation": "get_source", "script_id": id});
    let save = serde_json::json!({"operation": "save", "script_id": "demo", "source": "new"});

    assert!(ask("library", read("demo"))?.contains("old"));
    assert!(ask("other", read("demo"))?.contains("denied"));
    assert!(!ask("library", read("../../outside"))?.contains("secret"));

    let list = serde_json::json!({"operation": "list"});
    assert!(ask("library", list.clone())?.contains("demo"));
    assert!(ask("other", list)?.contains("denied"));
    let lint = |id: &str| serde_json::json!({"script_id": id});
    assert!(!ask_tool("ahk_lint", "library", lint("demo"))?.contains("denied"));
    assert!(ask_tool("ahk_lint", "library", lint("../../outside"))?.contains("denied"));

    let run = serde_json::json!({"operation": "run", "script_id": "demo"});
    assert!(ask("other", run)?.contains("denied"));

    // Promoting deletes the draft, so a name must not lead to another file.
    let own = setup.depot.join("other/own.ahk");
    fs::write(&own, "mine")?;
    let name = own.with_extension("");
    let promote = serde_json::json!({"operation": "promote", "script_id": name, "force": true});
    ask("other", promote.clone())?;
    ask("library", promote)?;
    assert_eq!(fs::read_to_string(&own)?, "mine");

    assert!(ask("other", save.clone())?.contains("denied"));
    assert_eq!(fs::read_to_string(&script)?, "old");
    ask("library", save)?;
    assert_eq!(fs::read_to_string(&script)?, "new");
    assert_eq!(fs::read_to_string(script.with_extension("ahk.bak"))?, "old");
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

/// After an update the bridge of the older version is still running. Starting ours replaces it.
#[test]
fn an_older_bridge_is_replaced() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new("older")?;
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    setup.port = listener.local_addr()?.port();
    let library = setup.depot.join("library").canonicalize()?;
    let older = serde_json::json!({"version": "0.0.9", "library": library}).to_string();
    let bridge = std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0; 1024];
            let count = stream.read(&mut request).unwrap_or(0);
            let request = String::from_utf8_lossy(&request[..count]).into_owned();
            let body = match request.split(' ').nth(1) {
                Some("/status") => "Server running",
                Some("/api/status") => &older,
                Some("/exit") => return,
                _ => "",
            };
            let size = body.len();
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {size}\r\n");
            write!(stream, "{head}Connection: close\r\n\r\n{body}").ok();
        }
    });
    let start = setup.cli(&["bridge", "start"])?;
    assert!(start.status.success(), "{}", text(&start));
    let url = format!("http://127.0.0.1:{}/api/status", setup.port);
    let info: serde_json::Value = ureq::get(&url).call()?.into_json()?;
    assert_eq!(info["program"], "ahkcraft-bridge");
    bridge.join().map_err(|_| "the older bridge failed")?;
    Ok(())
}

/// On a new PC the library folder does not exist yet. The server makes it if it lies in the
/// folder it may write to, and only then.
#[test]
fn the_server_unpacks_the_library_only_into_its_folder() -> Result<(), Box<dyn Error>> {
    let setup = Setup::new("fresh")?;
    let library = setup.depot.join("home").join("AhkCraft").join("library");
    let serve = |root: &std::path::Path| {
        setup
            .command(&["--mcp", "--automation-read-root"])
            .arg(root)
            .arg("--automation-write-root")
            .arg(root)
            .stdin(Stdio::null())
            .output()
    };
    assert!(serve(&setup.depot.join("other"))?.status.success());
    assert!(!library.exists());
    let start = serve(&library)?;
    assert!(start.status.success(), "{}", text(&start));
    assert!(library.join("scriptlets").is_dir());
    Ok(())
}
