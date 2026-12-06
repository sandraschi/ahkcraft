//! CLI and a one-shot MCP initialize for AhkCraft.
//! Run and stop stay on the AutoHotkey bridge. This binary does not bind a port.
#![forbid(unsafe_code)]

use ahkcraft_core::{dispatch, Command, Report};
use std::io::{self, BufRead, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--mcp") => mcp_once(),
        Some("status") | Some("--smoke") | None => {
            print_status(&dispatch(Command::Status));
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("unknown argument: {other}");
            eprintln!("usage: ahkcraft-mcp [status|--mcp]");
            ExitCode::from(2)
        }
    }
}

fn print_status(report: &Report) {
    let bridge = if report.bridge_up { "up" } else { "down" };
    println!(
        "depot={} scripts={} bridge={}",
        report.depot, report.script_count, bridge
    );
}

fn mcp_once() -> ExitCode {
    let stdin = io::stdin();
    let mut line = String::new();
    let _ = stdin.lock().read_line(&mut line);
    let id = serde_json::from_str::<serde_json::Value>(&line)
        .ok()
        .and_then(|value| value.get("id").cloned())
        .unwrap_or(serde_json::Value::Number(1.into()));
    let result = serde_json::json!({
        "protocolVersion": "2024-11-05",
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "ahkcraft", "version": "0.1.0" },
        "status": status_json(&dispatch(Command::Status))
    });
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    });
    let mut out = io::stdout().lock();
    if writeln!(out, "{body}").is_err() {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn status_json(report: &Report) -> serde_json::Value {
    serde_json::json!({
        "depot": report.depot,
        "scripts": report.script_count,
        "bridge": if report.bridge_up { "up" } else { "down" }
    })
}
