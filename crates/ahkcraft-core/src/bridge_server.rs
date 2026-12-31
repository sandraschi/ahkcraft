//! The bridge: a small web server on this PC that lists, starts and stops the scripts.
//!
//! Same addresses and answers as the `ScriptletCOMBridge.ahk` it replaces, without its faults
//! (`tests/fixtures/legacy/README.md`): it serves only this PC and its own page, starts only
//! scripts of the library, and stops exactly the script named.

use crate::catalog::{catalog_from_depot, catalog_from_headers, scan_paths};
use crate::processes::{port_holder, running_scripts, stop, RunningScript};
use crate::{detached, find_ahk_exe, resolve_depot, AhkError};
use craft_http_server::{
    host_matches_loopback, read_head, write_response, Head, RequestError, Response,
    DEFAULT_MAX_HEAD_BYTES, MAX_HEADERS,
};
use serde_json::json;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

const DASHBOARD: &str = include_str!("../assets/dashboard.html");
const TEXT: &str = "text/plain; charset=utf-8";
const PAGE_POLICY: &str = "default-src 'none'; script-src 'unsafe-inline'; \
    style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; \
    form-action 'none'";
const TIME_LIMIT: Duration = Duration::from_secs(5);
/// Browsers keep a few idle connections open; more than this is not a browser.
const MAX_CONNECTIONS: usize = 32;

#[derive(Clone, Debug)]
pub struct BridgeConfig {
    /// 0 takes a free port.
    pub port: u16,
    pub depot: PathBuf,
    /// `None` looks AutoHotkey up each time, so installing it later needs no restart.
    pub ahk_exe: Option<PathBuf>,
}

/// Why the server ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Exit,
    Restart,
}

pub struct Bridge {
    listener: TcpListener,
    state: Arc<State>,
}

struct State {
    port: u16,
    config: BridgeConfig,
    connections: AtomicUsize,
    ended: OnceLock<Ended>,
}

/// Run the bridge until someone ends it. `/restart` starts a fresh process in its place.
pub fn serve(port: u16) -> Result<(), AhkError> {
    let config = BridgeConfig {
        port,
        depot: resolve_depot()?,
        ahk_exe: None,
    };
    let depot = config.depot.clone();
    let bridge = Bridge::bind(config)?;
    match bridge.run() {
        Ended::Exit => Ok(()),
        Ended::Restart => detached::start_bridge(&depot, port),
    }
}

impl Bridge {
    /// Take the port. If something else has it, say who, and leave it alone.
    pub fn bind(config: BridgeConfig) -> Result<Self, AhkError> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, config.port));
        let taken = |why: &str| {
            let holder = port_holder(config.port).map_or(String::new(), |h| format!(" by {h}"));
            AhkError::Bridge(format!("port {} is taken{holder}: {why}", config.port))
        };
        // Windows lets us bind beside a program that listens on all addresses, so ask first.
        if config.port != 0
            && TcpStream::connect_timeout(&address, Duration::from_millis(500)).is_ok()
        {
            return Err(taken("a program answers there"));
        }
        let listener = TcpListener::bind(address).map_err(|e| taken(&e.to_string()))?;
        let port = listener
            .local_addr()
            .map_err(|e| AhkError::Bridge(format!("own port: {e}")))?
            .port();
        let state = Arc::new(State {
            port,
            config,
            connections: AtomicUsize::new(0),
            ended: OnceLock::new(),
        });
        Ok(Self { listener, state })
    }

    pub fn port(&self) -> u16 {
        self.state.port
    }

    pub fn run(self) -> Ended {
        loop {
            let accepted = self.listener.accept();
            if let Some(ended) = self.state.ended.get() {
                return *ended;
            }
            let Ok((stream, _)) = accepted else {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            };
            let state = Arc::clone(&self.state);
            if state.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                state.connections.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            std::thread::spawn(move || {
                state.serve_one(stream);
                state.connections.fetch_sub(1, Ordering::SeqCst);
            });
        }
    }
}

impl State {
    fn serve_one(&self, mut stream: TcpStream) {
        let mut buffer = Vec::new();
        let deadline = Instant::now() + TIME_LIMIT;
        let head = read_head(
            &mut stream,
            &mut buffer,
            DEFAULT_MAX_HEAD_BYTES,
            MAX_HEADERS,
            deadline,
        );
        let (response, ended) = match head {
            Ok((head, _)) => self.answer(&head),
            // A connection the browser opened in advance and never used.
            Err(RequestError::Timeout | RequestError::Incomplete) if buffer.is_empty() => return,
            Err(e) => (text(e.status_code(), format!("ERROR: {e}")), None),
        };
        write_response(&mut stream, &response, TIME_LIMIT, true).ok();
        if let Some(ended) = ended {
            self.ended.set(ended).ok();
            // Wakes the loop in `run`, which then sees that it is over.
            TcpStream::connect((Ipv4Addr::LOCALHOST, self.port)).ok();
        }
    }

    fn answer(&self, head: &Head) -> (Response, Option<Ended>) {
        let (path, query) = head.path.split_once('?').unwrap_or((&head.path, ""));
        let is_page = matches!(path, "/" | "/dashboard");
        if let Some(refused) = refusal(head, self.port, is_page) {
            return (refused, None);
        }
        if !matches!(head.method.as_str(), "GET" | "POST") {
            let reply = text(405, "ERROR: use GET or POST").with_header("Allow", "GET, POST");
            return (reply, None);
        }
        let Some(path) = percent_decode(path) else {
            return (text(400, "ERROR: the address is not valid text"), None);
        };
        let response = match path.as_str() {
            "/" => text(
                200,
                "Scriptlet Bridge Server v2.0 - Use /status, /scriptlets, /exit endpoints",
            ),
            "/status" => text(200, "Server running"),
            "/api/status" => self.identity(),
            "/scriptlets" => or_error(self.list()),
            "/dashboard" => Response::new(200, "text/html; charset=utf-8", DASHBOARD)
                .with_header("Content-Security-Policy", PAGE_POLICY),
            "/exit" => return (text(200, "Server shutting down..."), Some(Ended::Exit)),
            "/restart" => return (text(200, "Restarting bridge..."), Some(Ended::Restart)),
            "/stop" => or_error(self.stop_pid(query)),
            other => {
                if let Some(name) = other.strip_prefix("/run/") {
                    or_error(self.start(name))
                } else if let Some(name) = other.strip_prefix("/stop/") {
                    or_error(self.stop_script(name))
                } else {
                    text(404, "Unknown command")
                }
            }
        };
        (response, None)
    }

    fn identity(&self) -> Response {
        let body = json!({
            "program": "ahkcraft-bridge",
            "version": env!("CARGO_PKG_VERSION"),
            "pid": std::process::id(),
            "port": self.port,
            "library": self.config.depot.display().to_string(),
        });
        Response::json(200, body.to_string())
    }

    fn ahk_exe(&self) -> Result<PathBuf, AhkError> {
        self.config.ahk_exe.clone().map_or_else(find_ahk_exe, Ok)
    }

    fn running(&self) -> Result<Vec<RunningScript>, AhkError> {
        running_scripts(self.ahk_exe().ok().as_deref())
    }

    fn list(&self) -> Result<Response, AhkError> {
        let files = scan_paths(&self.config.depot)?;
        let running = self.running()?;
        // A damaged catalog file costs the nice names, not the list; the window reports it.
        let rows: Vec<serde_json::Value> = catalog_from_depot(&self.config.depot)
            .or_else(|_| catalog_from_headers(&self.config.depot))?
            .into_iter()
            .filter_map(|row| {
                let path = files.get(&row.id)?;
                let pids = pids_of(&running, path);
                Some(json!({
                    "id": row.id,
                    "name": row.name,
                    "description": row.description,
                    "path": path.display().to_string(),
                    "category": row.category,
                    "enabled": row.enabled,
                    "running": !pids.is_empty(),
                    "pids": pids,
                }))
            })
            .collect();
        Ok(Response::new(
            200,
            "application/json; charset=utf-8",
            serde_json::Value::from(rows).to_string(),
        ))
    }

    fn start(&self, name: &str) -> Result<Response, AhkError> {
        let Some(script) = self.find(name)? else {
            return Ok(text(404, format!("ERROR: Scriptlet not found - {name}")));
        };
        Command::new(self.ahk_exe()?)
            .arg(&script)
            .current_dir(&self.config.depot)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| AhkError::Bridge(format!("start {name}: {e}")))?;
        Ok(text(200, format!("SUCCESS: Started {name}")))
    }

    fn stop_script(&self, name: &str) -> Result<Response, AhkError> {
        let pids = match self.find(name)? {
            Some(path) => pids_of(&self.running()?, &path),
            None => Vec::new(),
        };
        if pids.is_empty() {
            return Ok(text(200, format!("INFO: {name} was not running")));
        }
        stop_all(&pids, name)
    }

    /// `/stop?pid=123`: one copy of a script, and only if it is a script of the library.
    fn stop_pid(&self, query: &str) -> Result<Response, AhkError> {
        let Some(pid) = query
            .split('&')
            .find_map(|part| part.strip_prefix("pid="))
            .and_then(|value| value.parse::<u32>().ok())
        else {
            return Ok(text(400, "ERROR: use /stop/NAME or /stop?pid=NUMBER"));
        };
        let running = self.running()?;
        let ours = scan_paths(&self.config.depot)?
            .values()
            .any(|path| pids_of(&running, path).contains(&pid));
        if ours {
            stop_all(&[pid], &format!("process {pid}"))
        } else {
            let answer = format!("ERROR: process {pid} runs no scriptlet");
            Ok(text(404, answer))
        }
    }

    /// The script called `name`, by its id or its place below `scriptlets`, with or without
    /// `.ahk`. The name is only compared, never made into a path.
    fn find(&self, name: &str) -> Result<Option<PathBuf>, AhkError> {
        let wanted = name.strip_suffix(".ahk").unwrap_or(name);
        let root = self.config.depot.join("scriptlets");
        let place = |path: &Path| {
            let below = path.strip_prefix(&root).unwrap_or(path).with_extension("");
            below.to_string_lossy().replace('\\', "/")
        };
        Ok(scan_paths(&self.config.depot)?
            .into_iter()
            .find(|(id, path)| {
                id.eq_ignore_ascii_case(wanted) || place(path).eq_ignore_ascii_case(wanted)
            })
            .map(|(_, path)| path))
    }
}

fn pids_of(running: &[RunningScript], script: &Path) -> Vec<u32> {
    running
        .iter()
        .filter(|process| process.runs(script))
        .map(|process| process.pid)
        .collect()
}

fn stop_all(pids: &[u32], name: &str) -> Result<Response, AhkError> {
    let mut left = Vec::new();
    for pid in pids {
        if !stop(*pid)? {
            left.push(pid.to_string());
        }
    }
    if left.is_empty() {
        return Ok(text(200, format!("SUCCESS: Stopped {name}")));
    }
    Err(AhkError::Bridge(format!(
        "{name} is still running, process {}",
        left.join(", ")
    )))
}

fn text(status: u16, body: impl Into<Vec<u8>>) -> Response {
    Response::new(status, TEXT, body)
}

fn or_error(result: Result<Response, AhkError>) -> Response {
    result.unwrap_or_else(|e| text(500, format!("ERROR: {e}")))
}

/// Browsers send `Origin` or `Sec-Fetch-Site` when another site is behind a request; programs
/// such as `curl` send neither. `Host` stops a foreign name that was pointed at this PC.
/// The pages themselves do nothing, so a link from elsewhere may open them.
fn refusal(head: &Head, port: u16, is_page: bool) -> Option<Response> {
    let read = || -> Result<bool, RequestError> {
        let Some(host) = head.header_str("host")? else {
            return Ok(false);
        };
        if !host_matches_loopback(host, port) {
            return Ok(false);
        }
        if is_page {
            return Ok(true);
        }
        let own_origin = head
            .header_str("origin")?
            .is_none_or(|origin| origin.eq_ignore_ascii_case(&format!("http://{host}")));
        let own_site = head
            .header_str("sec-fetch-site")?
            .is_none_or(|site| matches!(site, "same-origin" | "none"));
        Ok(own_origin && own_site)
    };
    match read() {
        Ok(true) => None,
        Ok(false) => Some(text(403, "ERROR: only this PC and the bridge's own page")),
        Err(e) => Some(text(e.status_code(), format!("ERROR: {e}"))),
    }
}

fn percent_decode(path: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let high = char::from(rest.next()?).to_digit(16)?;
        let low = char::from(rest.next()?).to_digit(16)?;
        bytes.push(u8::try_from(high * 16 + low).ok()?);
    }
    String::from_utf8(bytes)
        .ok()
        .filter(|text| !text.chars().any(char::is_control))
}
