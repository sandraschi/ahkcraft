//! The tools of AhkCraft. Window, command line and agents all go through [`call_tool`].

use crate::{
    ahk_dev_ops, bridge_base_url, ensure_bridge, find_ahk_exe, lint_scriptlet,
    lint_scriptlets_tree, lint_source_text, resolve_depot, scriptlet_ops, status_report,
    stop_bridge, AhkError, AutomationRoots, LintReport,
};
use crate::{builder::build, ops::check_read, scriptlet_path};
use serde_json::{json, Value};

/// The tool list as agents see it.
pub fn tools_schema() -> Value {
    json!([
        {
            "name": "ahkcraft_status",
            "description": "Library folder, number of scripts, whether the bridge answers, and where AutoHotkey is.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "scriptlet_ops",
            "description": "Scripts of the library: list, run, stop, list_running, get_source, get_metadata, save (replaces an existing script and keeps the previous text as .bak), promote. run executes real AutoHotkey code.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "operation": {
                        "type": "string",
                        "enum": ["list", "run", "stop", "list_running", "get_source", "get_metadata", "save", "promote"]
                    },
                    "script_id": { "type": "string" },
                    "source": { "type": "string", "format": "multiline", "description": "New text, for save" },
                    "category": { "type": "string" },
                    "hotkeys": { "type": "array", "items": { "type": "string" } },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "priority": { "type": "integer" },
                    "force": { "type": "boolean" }
                },
                "required": ["operation"]
            }
        },
        {
            "name": "ahk_lint",
            "description": "Check AutoHotkey v2 code without running it: one script by script_id, a text by source, or the whole library when neither is given.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "script_id": { "type": "string" },
                    "source": { "type": "string", "format": "multiline" }
                }
            },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "ahk_bridge",
            "description": "The local server that runs the scripts: status, start or stop. Scripts keep running when it stops.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "operation": { "type": "string", "enum": ["status", "start", "stop"] }
                },
                "required": ["operation"]
            }
        },
        {
            "name": "ahk_dev_ops",
            "description": "Help for writing AutoHotkey v2 scripts. generate: a new script from a description, written by the language model on this PC; it goes to scriptlets/ai_generated/ and is not run. help: texts by level (quick, reference, language, usage, tools, mcp_server); topic picks sections by heading.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "operation": { "type": "string", "enum": ["generate", "help", "show_help"] },
                    "prompt": { "type": "string" },
                    "filename": { "type": "string" },
                    "level": { "type": "string" },
                    "topic": { "type": "string" }
                },
                "required": ["operation"]
            }
        },
        {
            "name": "ahk_build",
            "description": "New script from choices, put together from tested building blocks. With wishes, the language model on this PC changes that script. It goes to scriptlets/ai_generated/ and is not run.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "trigger": { "type": "string", "enum": ["keys", "typed", "timer", "start"] },
                    "trigger_value": { "type": "string", "description": "keys: Ctrl+Alt+J. typed: the abbreviation. timer: minutes. start: nothing" },
                    "action": { "type": "string", "enum": ["program", "open", "insert", "window", "message", "other"] },
                    "action_value": { "type": "string", "format": "multiline", "description": "program: an .exe. open: web address, folder or file. insert, message: the text. window: left, right, maximize, minimize, on top" },
                    "only_in": { "type": "string", "description": "Only while this program is in front, like notepad.exe" },
                    "wishes": { "type": "string", "format": "multiline", "description": "Anything else, in your own words" },
                    "filename": { "type": "string" }
                },
                "required": ["trigger", "action"]
            }
        }
    ])
}

/// True for a call that changes nothing.
pub fn reads_only(tool: &str, args: &Value) -> bool {
    let operation = args["operation"].as_str().unwrap_or_default();
    match tool {
        "ahkcraft_status" | "ahk_lint" => true,
        "scriptlet_ops" => operation.starts_with("list") || operation.starts_with("get_"),
        "ahk_bridge" => operation == "status",
        "ahk_dev_ops" => operation.ends_with("help"),
        _ => false,
    }
}

/// Run one tool. A failure has `"success": false` and an `error`.
pub fn call_tool(name: &str, args: &Value, roots: Option<&AutomationRoots>) -> Value {
    let operation = args["operation"].as_str().unwrap_or_default();
    let result = match name {
        "ahkcraft_status" => Ok(status()),
        "scriptlet_ops" => Ok(scriptlet_ops(operation, args, roots)),
        "ahk_dev_ops" => Ok(ahk_dev_ops(operation, args, roots)),
        "ahk_build" => build(args, roots),
        "ahk_lint" => lint(args, roots),
        "ahk_bridge" => bridge(operation),
        other => Err(AhkError::Input(format!("unknown tool: {other}"))),
    };
    result.unwrap_or_else(|e| json!({ "success": false, "error": e.to_string() }))
}

fn status() -> Value {
    let depot = resolve_depot();
    let report = status_report(depot.as_deref().ok());
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "library": report.depot,
        "library_found": depot.is_ok(),
        "scripts": report.script_count,
        "bridge_up": report.bridge_up,
        "bridge_url": bridge_base_url(),
        "autohotkey": find_ahk_exe().ok(),
    })
}

fn bridge(operation: &str) -> Result<Value, AhkError> {
    let message = match operation {
        "status" => return Ok(status()),
        "start" => ensure_bridge(&resolve_depot()?).map(|()| "bridge is running")?,
        "stop" if stop_bridge()? => "bridge stopped; scripts keep running",
        "stop" => "bridge was not running",
        other => return Err(AhkError::Input(format!("unknown operation: {other:?}"))),
    };
    Ok(json!({ "success": true, "message": message }))
}

fn lint(args: &Value, roots: Option<&AutomationRoots>) -> Result<Value, AhkError> {
    let id = args["script_id"].as_str();
    if let Some(source) = args["source"].as_str() {
        return Ok(lint_json(&lint_source_text(id.unwrap_or("text"), source)));
    }
    let depot = resolve_depot()?;
    let target = match id {
        Some(id) => scriptlet_path(&depot, id),
        None => depot.join("scriptlets"),
    };
    check_read(roots, &target)?;
    let report = match id {
        Some(id) => lint_scriptlet(&depot, id),
        None => lint_scriptlets_tree(&depot),
    }?;
    Ok(lint_json(&report))
}

fn lint_json(report: &LintReport) -> Value {
    let findings: Vec<Value> = report
        .findings
        .iter()
        .map(|f| {
            json!({
                "path": f.path, "line": f.line, "rule": f.rule,
                "severity": f.severity, "message": f.message,
            })
        })
        .collect();
    json!({
        "label": report.label,
        "files_with_issues": report.files_with_issues,
        "findings": findings,
    })
}
