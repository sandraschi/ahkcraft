//! The bridge over real sockets and real processes, on free ports, never on 10764.

use ahkcraft_core::bridge_server::{Bridge, BridgeConfig, Ended};
use serde_json::Value;
use std::error::Error;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::Duration;

type Outcome = Result<(), Box<dyn Error>>;

/// The scripts the old bridge was recorded with.
const SCRIPTS: [(&str, &str); 5] = [
    (
        "zzfix_notes.ahk",
        "; @description: first line\n; @description: second line\n",
    ),
    ("my_zzfix_notes.ahk", "#Requires AutoHotkey v2.0+\n"),
    (
        "zzfix_umlaut.ahk",
        "; @description: gr\u{fc}\u{df}e \u{2014} dash\n",
    ),
    ("sub/zzfix-nested.ahk", "; @description: nested\n"),
    ("ai_generated/zzfix_draft.ahk", "; @description: draft\n"),
];

struct Reply {
    status: u16,
    head: String,
    body: String,
}

struct Running {
    port: u16,
    depot: PathBuf,
    thread: Option<JoinHandle<Ended>>,
}

impl Running {
    fn start(name: &str) -> Result<Self, Box<dyn Error>> {
        let depot =
            std::env::temp_dir().join(format!("ahkcraft-bridge-{name}-{}", std::process::id()));
        fs::remove_dir_all(&depot).ok();
        for (file, text) in SCRIPTS {
            let path = depot.join("scriptlets").join(file);
            fs::create_dir_all(path.parent().ok_or("parent")?)?;
            fs::write(path, text)?;
        }
        let bridge = Bridge::bind(BridgeConfig {
            port: 0,
            depot: depot.clone(),
            ahk_exe: Some(PathBuf::from(env!("CARGO_BIN_EXE_ahkcraft-test-stand-in"))),
        })?;
        let port = bridge.port();
        Ok(Self {
            port,
            depot,
            thread: Some(std::thread::spawn(move || bridge.run())),
        })
    }

    fn send(&self, method: &str, path: &str, headers: &str) -> Result<Reply, Box<dyn Error>> {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port))?;
        stream.set_read_timeout(Some(Duration::from_secs(20)))?;
        write!(stream, "{method} {path} HTTP/1.1\r\n{headers}\r\n")?;
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes)?;
        let text = String::from_utf8(bytes)?;
        let (head, body) = text.split_once("\r\n\r\n").ok_or("no head")?;
        let status = head.split(' ').nth(1).ok_or("no status")?.parse()?;
        Ok(Reply {
            status,
            head: head.to_ascii_lowercase(),
            body: body.to_string(),
        })
    }

    fn get(&self, path: &str) -> Result<Reply, Box<dyn Error>> {
        self.send("GET", path, &format!("Host: 127.0.0.1:{}\r\n", self.port))
    }

    fn rows(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        Ok(serde_json::from_str(&self.get("/scriptlets")?.body)?)
    }

    fn running(&self) -> Result<Vec<String>, Box<dyn Error>> {
        Ok(self
            .rows()?
            .iter()
            .filter(|row| row["running"] == true)
            .filter_map(|row| row["id"].as_str().map(str::to_string))
            .collect())
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        for id in self.running().unwrap_or_default() {
            self.get(&format!("/stop/{id}")).ok();
        }
        self.get("/exit").ok();
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
        fs::remove_dir_all(&self.depot).ok();
    }
}

/// A page of another site can neither read answers nor start a script.
#[test]
fn other_sites_are_refused() -> Outcome {
    let bridge = Running::start("sites")?;
    let port = bridge.port;
    let local = format!("Host: localhost:{port}\r\n");
    for headers in [
        format!("{local}Origin: https://example.com\r\n"),
        format!("{local}Origin: null\r\n"),
        format!("{local}Origin: http://localhost:1\r\n"),
        format!("{local}Sec-Fetch-Site: cross-site\r\n"),
        format!("{local}Sec-Fetch-Site: same-site\r\n"),
        format!("Host: example.com:{port}\r\n"),
    ] {
        for (method, path) in [
            ("GET", "/run/zzfix_notes.ahk"),
            ("POST", "/run/zzfix_notes.ahk"),
            ("GET", "/scriptlets"),
            ("GET", "/exit"),
        ] {
            let reply = bridge.send(method, path, &headers)?;
            assert_eq!(reply.status, 403, "{method} {path} with {headers}");
            assert!(!reply.head.contains("access-control-allow"));
        }
    }
    assert!(bridge.running()?.is_empty());

    let own = format!("{local}Origin: http://localhost:{port}\r\nSec-Fetch-Site: same-origin\r\n");
    assert_eq!(bridge.send("GET", "/scriptlets", &own)?.status, 200);
    // Following a link to the page is fine; putting it into a frame is not.
    let link = format!("{local}Sec-Fetch-Site: cross-site\r\n");
    let page = bridge.send("GET", "/dashboard", &link)?;
    assert_eq!(page.status, 200);
    assert!(page.head.contains("frame-ancestors 'none'"));
    Ok(())
}

/// Only scripts of the library run, whatever the name looks like.
#[test]
fn a_name_cannot_leave_the_library() -> Outcome {
    let bridge = Running::start("names")?;
    fs::write(bridge.depot.join("outside.ahk"), "")?;
    fs::create_dir_all(bridge.depot.join("scriptlets/lib"))?;
    fs::write(bridge.depot.join("scriptlets/lib/helper.ahk"), "")?;
    let absolute = bridge.depot.join("outside.ahk").display().to_string();
    for name in [
        "../outside.ahk",
        "..%2Foutside.ahk",
        "..%5Coutside.ahk",
        "sub/../../outside.ahk",
        "lib/helper.ahk",
        "helper",
        "",
        &absolute.replace('\\', "/"),
    ] {
        let reply = bridge.get(&format!("/run/{name}"))?;
        assert_eq!(reply.status, 404, "{name}: {}", reply.body);
    }
    assert_eq!(bridge.get("/run/%ff.ahk")?.status, 400);
    Ok(())
}

/// Start, list and stop: exact names, subfolders, one copy by its process number.
#[test]
fn started_scripts_are_reported_and_stopped_exactly() -> Outcome {
    let bridge = Running::start("run")?;
    for name in ["zzfix_notes.ahk", "my_zzfix_notes", "zzfix-nested.ahk"] {
        let reply = bridge.get(&format!("/run/{name}"))?;
        assert_eq!(reply.status, 200, "{}", reply.body);
        assert!(reply.body.starts_with("SUCCESS"));
    }
    assert_eq!(
        bridge.running()?,
        ["my_zzfix_notes", "zzfix-nested", "zzfix_notes"]
    );

    bridge.get("/stop/.")?;
    bridge.get("/stop/zz.ix.nes")?;
    assert_eq!(bridge.running()?.len(), 3);
    assert!(bridge
        .get("/stop/zzfix_notes.ahk")?
        .body
        .starts_with("SUCCESS"));
    assert_eq!(bridge.running()?, ["my_zzfix_notes", "zzfix-nested"]);

    bridge.get("/run/zzfix-nested")?;
    let pids = |rows: &[Value]| -> Vec<u64> {
        rows.iter()
            .filter(|row| row["id"] == "zzfix-nested")
            .filter_map(|row| row["pids"].as_array())
            .flatten()
            .filter_map(Value::as_u64)
            .collect()
    };
    let both = pids(&bridge.rows()?);
    assert_eq!(both.len(), 2);
    assert_eq!(bridge.get(&format!("/stop?pid={}", both[0]))?.status, 200);
    assert_eq!(pids(&bridge.rows()?), both[1..]);
    // A script that is given another script as its argument is not that script.
    let mut other = std::process::Command::new(env!("CARGO_BIN_EXE_ahkcraft-test-stand-in"))
        .arg(bridge.depot.join("elsewhere.ahk"))
        .arg(bridge.depot.join("scriptlets").join("zzfix_notes.ahk"))
        .spawn()?;
    let running = bridge.running();
    other.kill()?;
    other.wait()?;
    assert_eq!(running?, ["my_zzfix_notes", "zzfix-nested"]);
    // This test is a process too, but not a script.
    let own = bridge.get(&format!("/stop?pid={}", std::process::id()))?;
    assert_eq!(own.status, 404);
    Ok(())
}

/// A taken port is reported with its holder, which is left alone.
#[test]
fn a_taken_port_names_its_holder() -> Outcome {
    let holder = TcpListener::bind(("127.0.0.1", 0))?;
    let port = holder.local_addr()?.port();
    let error = Bridge::bind(BridgeConfig {
        port,
        depot: std::env::temp_dir(),
        ahk_exe: None,
    })
    .err()
    .ok_or("bound a taken port")?
    .to_string();
    assert!(error.contains(&port.to_string()), "{error}");
    if cfg!(windows) {
        assert!(error.contains(&std::process::id().to_string()), "{error}");
    }
    TcpStream::connect(("127.0.0.1", port))?;
    Ok(())
}

/// `/exit` and `/restart` answer before the server ends.
#[test]
fn exit_and_restart_answer_first() -> Outcome {
    for (path, ended) in [("/exit", Ended::Exit), ("/restart", Ended::Restart)] {
        let mut bridge = Running::start(path.trim_start_matches('/'))?;
        assert_eq!(bridge.get(path)?.status, 200);
        let thread = bridge.thread.take().ok_or("thread")?;
        assert_eq!(thread.join().map_err(|_| "server panicked")?, ended);
        assert!(TcpStream::connect(("127.0.0.1", bridge.port)).is_err());
    }
    Ok(())
}

/// Clients of the old bridge get the answers they know, apart from the recorded faults.
#[test]
fn answers_match_the_old_bridge() -> Outcome {
    let bridge = Running::start("legacy")?;
    let recorded: Value =
        serde_json::from_str(include_str!("../fixtures/legacy/bridge_endpoints.json"))?;
    let step = |name: &str| -> Result<(String, String), Box<dyn Error>> {
        let steps = recorded["steps"].as_array().ok_or("steps")?;
        let step = steps
            .iter()
            .find(|step| step["name"] == name)
            .ok_or_else(|| format!("no step {name}"))?;
        let path = step["request"]["path"].as_str().ok_or("path")?;
        let body = step["response"]["body"].as_str().ok_or("body")?;
        Ok((path.to_string(), body.to_string()))
    };
    // The old bridge sent 200 with every answer.
    for (name, status) in [
        ("root", 200),
        ("status", 200),
        ("unknown_path", 404),
        ("run_missing", 404),
        ("stop_not_running", 200),
        ("run_first", 200),
        ("run_second", 200),
        ("stop_first", 200),
        ("run_nested_by_path", 200),
    ] {
        let (path, body) = step(name)?;
        let reply = bridge.get(&path)?;
        assert_eq!((reply.status, reply.body), (status, body), "{name}");
    }

    let (path, body) = step("list_nothing_running")?;
    let old: Vec<Value> = serde_json::from_str(&body)?;
    let new: Vec<Value> = serde_json::from_str(&bridge.get(&path)?.body)?;
    assert_eq!(new.len(), old.len());
    let depot = bridge.depot.display().to_string();
    for row in &old {
        let id = row["id"].as_str().ok_or("id")?;
        let found = new.iter().find(|r| r["id"] == id).ok_or("missing row")?;
        assert_eq!(found["name"], row["name"]);
        assert_eq!(found["enabled"], row["enabled"]);
        let place = row["path"].as_str().ok_or("path")?;
        assert_eq!(found["path"], place.replace("<depot>", &depot));
        if id == "zzfix_umlaut" {
            assert_eq!(found["description"], "gr\u{fc}\u{df}e \u{2014} dash");
        } else {
            assert_eq!(found["description"], row["description"]);
        }
        assert!(found["category"].is_string());
    }
    Ok(())
}
