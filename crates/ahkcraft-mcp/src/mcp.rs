//! MCP 2024-11-05 stdio server over the tools of `ahkcraft-core`.

use ahkcraft_core::{call_tool, tools_schema, AutomationRoots};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

const VERSION: &str = env!("CARGO_PKG_VERSION");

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
            "result": { "tools": tools_schema() }
        })),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            let payload = call_tool(name, &args, Some(roots));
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
    use super::handle_mcp_request;
    use ahkcraft_core::{call_tool, tools_schema, AutomationRoots};
    use serde_json::json;
    use std::path::PathBuf;

    /// Every tool in the list is one the server can run.
    #[test]
    fn every_listed_tool_is_known() {
        let tools = tools_schema().as_array().cloned().unwrap_or_default();
        assert!(tools.len() >= 2);
        for tool in &tools {
            let name = tool["name"].as_str().unwrap_or_default();
            // An operation that does not exist: nothing runs, but the tool itself is found.
            let out = call_tool(name, &json!({"operation": "none", "source": ""}), None);
            assert!(!out.to_string().contains("unknown tool"), "{name}");
        }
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
        let library = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../library"));
        let Ok(roots) = AutomationRoots::normalize(library.clone(), library) else {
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
    }
}
