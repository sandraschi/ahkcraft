//! CLI and MCP stdio server for AhkCraft.
#![forbid(unsafe_code)]

mod mcp;

use ahkcraft_core::{
    ahk_dev_ops, bridge_port, bridge_server, call_tool, dispatch, dispatch_run, dispatch_stop,
    ensure_bridge, find_depot,
    library::{library_report, never_unpack, unpack_inside},
    lint_scriptlet, lint_scriptlets_tree, resolve_depot, scriptlet_ops, serve_bridge,
    status_report, stop_bridge, tools_schema, AhkError, AutomationRoots, Command, DispatchResult,
    LintReport, ListSource, SERVE_FLAG,
};
use mcp::run_mcp_stdio;
use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == SERVE_FLAG) {
        return match serve_bridge(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    if args.iter().any(|a| a == "--mcp") {
        return run_mcp_mode(&args);
    }

    let mut iter = args.iter();
    match iter.next().map(String::as_str) {
        Some("list") => print_list(),
        Some("run") => match iter.next() {
            Some(id) => print_action(dispatch_run(id)),
            None => usage_exit(),
        },
        Some("stop") => match iter.next() {
            Some(id) => print_action(dispatch_stop(id)),
            None => usage_exit(),
        },
        Some("lint") => match iter.next() {
            Some(id) => print_lint_scriptlet(id),
            None => usage_exit(),
        },
        Some("lint-tree") => print_lint_tree(),
        Some("commands") => {
            let mut tools = tools_schema();
            for tool in tools.as_array_mut().into_iter().flatten() {
                tool["id"] = tool["name"].clone();
            }
            print_json(serde_json::json!({ "commands": tools }));
            ExitCode::SUCCESS
        }
        Some("library") => print_library(),
        Some("bridge") => bridge_command(iter.next().map(String::as_str), &args),
        Some("scriptlet-ops") => {
            let op = iter.next().map(String::as_str).unwrap_or("list");
            let script_id = iter.next().map(String::as_str);
            let mut payload = serde_json::json!({ "operation": op });
            if let Some(id) = script_id {
                payload["script_id"] = serde_json::json!(id);
            }
            if op == "save" && script_id.is_none() {
                return usage_exit();
            }
            if op == "save" {
                match std::io::read_to_string(std::io::stdin()) {
                    Ok(source) => payload["source"] = source.into(),
                    Err(e) => {
                        eprintln!("read the new text: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            }
            print_outcome(scriptlet_ops(op, &payload, None))
        }
        Some("dev-ops") => {
            let op = iter.next().map(String::as_str).unwrap_or("help");
            let mut payload = serde_json::json!({ "operation": op });
            if op == "generate" {
                if let Some(prompt) = iter.next() {
                    payload["prompt"] = serde_json::json!(prompt);
                }
                if let Some(name) = iter.next() {
                    payload["filename"] = serde_json::json!(name);
                }
            } else {
                for name in ["level", "topic"] {
                    if let Some(value) = iter.next() {
                        payload[name] = serde_json::json!(value);
                    }
                }
            }
            print_outcome(ahk_dev_ops(op, &payload, None))
        }
        Some("build") => {
            let mut payload = serde_json::json!({});
            for pair in iter {
                let Some((name, value)) = pair.split_once('=') else {
                    return usage_exit();
                };
                payload[name] = value.into();
            }
            print_outcome(call_tool("ahk_build", &payload, None))
        }
        Some("status") | Some("--smoke") | None => {
            print_status(&status_report(find_depot().as_deref()));
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("unknown argument: {other}");
            usage_exit()
        }
    }
}

fn run_mcp_mode(args: &[String]) -> ExitCode {
    let read = flag_value(args, "--automation-read-root");
    let write = flag_value(args, "--automation-write-root");
    let (Some(read), Some(write)) = (read, write) else {
        eprintln!("ahkcraft-mcp --mcp requires --automation-read-root and --automation-write-root");
        return ExitCode::from(2);
    };
    let roots = unpack_inside(write.as_ref())
        .and_then(|()| AutomationRoots::normalize(read.into(), write.into()));
    match roots {
        Ok(roots) => {
            never_unpack();
            run_mcp_stdio(roots);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

/// `serve` stays in the foreground, `start` leaves a bridge running on its own.
fn bridge_command(verb: Option<&str>, args: &[String]) -> ExitCode {
    if verb != Some("serve") && args.iter().any(|a| a == "--port") {
        eprintln!("--port is for serve; start and stop use the address in AHKCRAFT_BRIDGE_URL");
        return ExitCode::from(2);
    }
    let port = match flag_value(args, "--port") {
        Some(text) => text
            .parse()
            .map_err(|_| AhkError::Input(format!("not a port: {text}"))),
        None => bridge_port(),
    };
    let result = match verb {
        Some("serve") => port
            .and_then(|port| bridge_server::serve(port, &resolve_depot()?))
            .map(|()| "bridge ended"),
        Some("start") => resolve_depot()
            .and_then(|depot| ensure_bridge(&depot))
            .map(|()| "bridge is running"),
        Some("stop") => stop_bridge().map(|was_up| {
            if was_up {
                "bridge stopped; scripts keep running"
            } else {
                "bridge was not running"
            }
        }),
        _ => return usage_exit(),
    };
    match result {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|idx| args.get(idx + 1).cloned())
}

fn usage_exit() -> ExitCode {
    eprintln!(
        "usage: ahkcraft-mcp [status|list|run ID|stop ID|lint ID|lint-tree|commands|library|bridge serve|start|stop|scriptlet-ops OP [ID]|dev-ops OP [prompt]|build trigger=... action=... [name=value]]"
    );
    eprintln!("       ahkcraft-mcp --mcp --automation-read-root PATH --automation-write-root PATH");
    ExitCode::from(2)
}

fn print_status(report: &ahkcraft_core::Report) {
    let bridge = if report.bridge_up { "up" } else { "down" };
    println!(
        "depot={} scripts={} bridge={}",
        report.depot, report.script_count, bridge
    );
}

/// Where the scripts are, and what bringing the user's copy up to date changed or left alone.
fn print_library() -> ExitCode {
    match resolve_depot() {
        Ok(path) => {
            println!("library={}", path.display());
            if let Some(report) = library_report() {
                println!(
                    "added={} updated={}",
                    report.added.len(),
                    report.updated.len()
                );
                for name in &report.kept {
                    println!("kept, changed by you\t{name}");
                }
                for name in &report.deleted {
                    println!("not restored, deleted by you\t{name}");
                }
                for problem in &report.failed {
                    println!("not updated\t{problem}");
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn print_list() -> ExitCode {
    match dispatch(Command::List) {
        Ok(DispatchResult::List { scriptlets, source }) => {
            let src = match source {
                ListSource::Bridge => "bridge",
                ListSource::Depot => "depot",
            };
            println!("source={src} count={}", scriptlets.len());
            for row in scriptlets {
                let run = if row.running { "running" } else { "idle" };
                println!(
                    "{}\t{}\t{}\t{}\t{}",
                    row.id, row.category, run, row.hotkeys, row.name
                );
            }
            ExitCode::SUCCESS
        }
        Ok(_) => {
            eprintln!("unexpected dispatch response");
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn print_lint(report: &LintReport) {
    println!(
        "label={} findings={} files={}",
        report.label,
        report.findings.len(),
        report.files_with_issues
    );
    for row in &report.findings {
        println!(
            "{}\tL{}\t{}\t{}\t{}",
            row.path, row.line, row.rule, row.severity, row.message
        );
    }
}

fn print_lint_scriptlet(id: &str) -> ExitCode {
    let depot = match resolve_depot() {
        Ok(path) => path,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    match lint_scriptlet(&depot, id) {
        Ok(report) => {
            print_lint(&report);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn print_lint_tree() -> ExitCode {
    let depot = match resolve_depot() {
        Ok(path) => path,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    match lint_scriptlets_tree(&depot) {
        Ok(report) => {
            print_lint(&report);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn print_action(result: Result<DispatchResult, AhkError>) -> ExitCode {
    match result {
        Ok(DispatchResult::Action { ok, message }) => {
            println!("{message}");
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Ok(_) => {
            eprintln!("unexpected dispatch response");
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn print_outcome(value: serde_json::Value) -> ExitCode {
    let failed = value["success"] == false || value["found"] == false;
    print_json(value);
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn print_json(value: serde_json::Value) {
    if let Ok(text) = serde_json::to_string_pretty(&value) {
        println!("{text}");
    }
}
