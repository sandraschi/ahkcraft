//! MCP 2024-11-05 stdio server with `scriptlet_ops` and `ahk_dev_ops` tools.

use ahkcraft_core::{ahk_dev_ops, scriptlet_ops, AutomationRoots};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn mcp_tools_schema() -> Value {
    json!([
        {
            "name": "scriptlet_ops",
            "description": "Scriptlet lifecycle (list, run, stop, list_running, get_source, get_metadata, promote). Same surface as autohotkey-mcp.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "operation": {
                        "type": "string",
                        "enum": ["list", "run", "stop", "list_running", "get_source", "get_metadata", "promote"]
                    },
                    "script_id": { "type": "string" },
                    "pid": { "type": "integer" },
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
            "name": "ahk_dev_ops",
            "description": "AHK authoring helpers (generate via localhost LLM, help). generate writes only under scriptlets/ai_generated/.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "operation": {
                        "type": "string",
                        "enum": ["generate", "help", "show_help"]
                    },
                    "prompt": { "type": "string" },
                    "filename": { "type": "string" },
                    "level": { "type": "string" },
                    "topic": { "type": "string" }
                },
                "required": ["operation"]
            }
        }
    ])
}

fn tool_result(value: Value) -> (String, bool) {
    let is_error = value
        .get("success")
        .and_then(Value::as_bool)
        .is_some_and(|ok| !ok);
    let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string());
    (text, is_error)
}

pub fn handle_mcp_request(req: &Value, roots: &AutomationRoots) -> Option<Value> {
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let id = req.get("id").cloned();

    if method.starts_with("notifications/") {
        return None;
    }
    let req_id = id?;

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "ahkcraft-mcp", "version": VERSION }
            }
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": { "tools": mcp_tools_schema() }
        })),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            let payload = match name {
                "scriptlet_ops" => {
                    let op = args.get("operation").and_then(Value::as_str).unwrap_or("");
                    scriptlet_ops(op, &args, Some(roots))
                }
                "ahk_dev_ops" => {
                    let op = args.get("operation").and_then(Value::as_str).unwrap_or("");
                    ahk_dev_ops(op, &args, Some(roots))
                }
                other => json!({"success": false, "error": format!("Unknown tool: {other}")}),
            };
            let (text, is_error) = tool_result(payload);
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "content": [{ "type": "text", "text": text }],
                    "isError": is_error
                }
            }))
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": { "code": -32601, "message": format!("Method not found: {method}") }
        })),
    }
}

pub fn run_mcp_stdio(roots: AutomationRoots) {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(resp) = handle_mcp_request(&req, &roots) {
            if let Ok(s) = serde_json::to_string(&resp) {
                let _ = writeln!(stdout, "{s}");
                let _ = stdout.flush();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{handle_mcp_request, mcp_tools_schema};
    use ahkcraft_core::AutomationRoots;
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn lists_two_tools() {
        let tools = mcp_tools_schema().as_array().cloned().unwrap_or_default();
        assert_eq!(tools.len(), 2);
    }

    #[test]
    fn initialize_returns_server_info() {
        let tmp = std::env::temp_dir();
        let Ok(roots) = AutomationRoots::normalize(tmp.clone(), tmp) else {
            return;
        };
        let resp = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize"}),
            &roots,
        );
        assert_eq!(
            resp.as_ref()
                .and_then(|r| r["result"]["serverInfo"]["name"].as_str()),
            Some("ahkcraft-mcp")
        );
    }

    #[test]
    fn scriptlet_list_smoke() {
        let tmp = std::env::temp_dir();
        let Ok(roots) = AutomationRoots::normalize(tmp.clone(), tmp) else {
            return;
        };
        let resp = handle_mcp_request(
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {
                    "name": "scriptlet_ops",
                    "arguments": { "operation": "list" }
                }
            }),
            &roots,
        );
        assert_eq!(
            resp.as_ref().map(|r| &r["result"]["isError"]),
            Some(&json!(false))
        );
        let _ = PathBuf::from(".");
    }
}
