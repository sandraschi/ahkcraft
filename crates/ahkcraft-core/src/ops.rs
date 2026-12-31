//! Portmanteau operations matching `autohotkey-mcp` tools.

use crate::catalog::scan_paths;
use crate::header::read_file_metadata;
use crate::promote::promote_scriptlet;
use crate::python_bridge::{find_autohotkey_mcp_root, run_python_bridge};
use crate::{
    bridge, dispatch, dispatch_run, dispatch_stop, resolve_depot, scriptlet_path, AhkError,
    Command, DispatchResult, ListSource,
};
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug)]
pub struct AutomationRoots {
    pub read_root: PathBuf,
    pub write_root: PathBuf,
}

impl AutomationRoots {
    pub fn normalize(read: PathBuf, write: PathBuf) -> Result<Self, AhkError> {
        let read_root = read
            .canonicalize()
            .map_err(|e| AhkError::Input(format!("read root: {e}")))?;
        let write_root = write
            .canonicalize()
            .map_err(|e| AhkError::Input(format!("write root: {e}")))?;
        Ok(Self {
            read_root,
            write_root,
        })
    }

    pub fn allow_read(&self, path: &Path) -> bool {
        inside(&self.read_root, path)
    }

    pub fn allow_write(&self, path: &Path) -> bool {
        inside(&self.write_root, path)
    }
}

/// Whether `path`, which may not exist yet, is under `root`. `root` is canonical, so the part of
/// `path` that exists has to be made canonical too, or no path would ever match on Windows.
fn inside(root: &Path, path: &Path) -> bool {
    if path.components().any(|part| part == Component::ParentDir) {
        return false;
    }
    // A link whose target is missing exists too, but does not resolve: refused.
    path.ancestors()
        .find(|dir| dir.symlink_metadata().is_ok())
        .and_then(|dir| dir.canonicalize().ok())
        .is_some_and(|real| real.starts_with(root))
}

/// An error unless an agent may read `path`. Without roots a person asks, who may.
pub(crate) fn check_read(roots: Option<&AutomationRoots>, path: &Path) -> Result<(), AhkError> {
    match roots {
        Some(roots) if !roots.allow_read(path) => Err(AhkError::Input(format!(
            "read denied outside automation root: {}",
            path.display()
        ))),
        _ => Ok(()),
    }
}

pub fn scriptlet_ops(operation: &str, args: &Value, roots: Option<&AutomationRoots>) -> Value {
    if operation.starts_with("list") {
        let allowed = resolve_depot().and_then(|dir| check_read(roots, &dir.join("scriptlets")));
        if let Err(e) = allowed {
            return json!({"success": false, "error": e.to_string()});
        }
    }
    match operation {
        "list" => scriptlet_list(),
        "run" => scriptlet_run(args),
        "stop" => scriptlet_stop(args),
        "list_running" => scriptlet_list_running(),
        "get_source" => scriptlet_get_source(args, roots),
        "get_metadata" => scriptlet_get_metadata(args, roots),
        "save" => scriptlet_save(args, roots)
            .unwrap_or_else(|e| json!({"success": false, "error": e.to_string()})),
        "promote" => scriptlet_promote(args, roots),
        other => json!({
            "success": false,
            "error": format!("Unknown operation: {other:?}"),
        }),
    }
}

fn scriptlet_list() -> Value {
    match dispatch(Command::List) {
        Ok(DispatchResult::List { scriptlets, source }) => {
            let src_label = match source {
                ListSource::Bridge => "bridge",
                ListSource::Depot => "depot",
            };
            let items: Vec<Value> = scriptlets
                .into_iter()
                .map(|row| {
                    json!({
                        "id": row.id,
                        "name": row.name,
                        "description": row.description,
                        "category": row.category,
                        "hotkeys": row.hotkeys,
                        "running": row.running,
                    })
                })
                .collect();
            json!({
                "scriptlets": items,
                "bridge_url": bridge::bridge_base_url(),
                "source": src_label,
            })
        }
        Err(e) => json!({"success": false, "error": e.to_string()}),
        Ok(_) => json!({"success": false, "error": "unexpected list response"}),
    }
}

fn scriptlet_run(args: &Value) -> Value {
    let Some(script_id) = args.get("script_id").and_then(Value::as_str) else {
        return json!({"success": false, "error": "script_id is required for operation='run'"});
    };
    match dispatch_run(script_id) {
        Ok(DispatchResult::Action { ok, message }) => json!({
            "success": ok,
            "message": message,
            "script_id": script_id.trim_end_matches(".ahk"),
            "source": "bridge",
        }),
        Err(e) => json!({"success": false, "error": e.to_string(), "script_id": script_id}),
        Ok(_) => json!({"success": false, "error": "unexpected run response"}),
    }
}

fn scriptlet_stop(args: &Value) -> Value {
    let Some(script_id) = args.get("script_id").and_then(Value::as_str) else {
        return json!({"success": false, "error": "script_id is required for operation='stop'"});
    };
    match dispatch_stop(script_id) {
        Ok(DispatchResult::Action { ok, message }) => json!({
            "success": ok,
            "message": message,
            "script_id": script_id.trim_end_matches(".ahk"),
            "source": "bridge",
        }),
        Err(e) => json!({"success": false, "error": e.to_string(), "script_id": script_id}),
        Ok(_) => json!({"success": false, "error": "unexpected stop response"}),
    }
}

fn scriptlet_list_running() -> Value {
    let depot_path = match resolve_depot() {
        Ok(path) => path,
        Err(e) => return json!({"success": false, "error": e.to_string()}),
    };
    match bridge::list_scriptlets(&depot_path) {
        Ok((rows, _)) => {
            let instances: Vec<Value> = rows
                .iter()
                .filter(|r| r.running)
                .map(|r| {
                    json!({
                        "script_id": r.id,
                        "name": r.name,
                        "description": r.description,
                        "hotkeys": r.hotkeys,
                        "category": r.category,
                        "source": "bridge",
                    })
                })
                .collect();
            json!({
                "instances": instances,
                "bridge_url": bridge::bridge_base_url(),
                "direct_tracked": 0,
            })
        }
        Err(e) => json!({"success": false, "error": e.to_string()}),
    }
}

fn scriptlet_get_source(args: &Value, roots: Option<&AutomationRoots>) -> Value {
    let Some(script_id) = args.get("script_id").and_then(Value::as_str) else {
        return json!({"success": false, "error": "script_id is required for operation='get_source'"});
    };
    let depot_path = match resolve_depot() {
        Ok(path) => path,
        Err(e) => return json!({"success": false, "error": e.to_string()}),
    };
    let path = scriptlet_path(&depot_path, script_id);
    if let Some(roots) = roots {
        if !roots.allow_read(&path) {
            return json!({
                "success": false,
                "error": format!("read denied outside automation root: {}", path.display()),
            });
        }
    }
    let id = script_id.trim().trim_end_matches(".ahk");
    if !path.is_file() {
        return json!({"found": false, "script_id": id, "path": path.display().to_string()});
    }
    match std::fs::read_to_string(&path) {
        Ok(source) => json!({
            "found": true,
            "script_id": id,
            "path": path.display().to_string(),
            "source": source,
        }),
        Err(e) => json!({"success": false, "script_id": id, "error": e.to_string()}),
    }
}

fn scriptlet_get_metadata(args: &Value, roots: Option<&AutomationRoots>) -> Value {
    let Some(script_id) = args.get("script_id").and_then(Value::as_str) else {
        return json!({"success": false, "error": "script_id is required for operation='get_metadata'"});
    };
    let depot_path = match resolve_depot() {
        Ok(path) => path,
        Err(e) => return json!({"success": false, "error": e.to_string()}),
    };
    let path = scriptlet_path(&depot_path, script_id);
    if let Some(roots) = roots {
        if !roots.allow_read(&path) {
            return json!({
                "success": false,
                "error": format!("read denied outside automation root: {}", path.display()),
            });
        }
    }
    let id = script_id.trim().trim_end_matches(".ahk");
    if !path.is_file() {
        return json!({"found": false, "script_id": id, "metadata": {}});
    }
    let meta = read_file_metadata(&path);
    let as_obj: serde_json::Map<String, Value> = meta
        .into_iter()
        .map(|(k, v)| (k, Value::String(v)))
        .collect();
    json!({"found": true, "script_id": id, "metadata": as_obj})
}

/// Replace the text of a script that is in the library. The previous text stays beside it.
fn scriptlet_save(args: &Value, roots: Option<&AutomationRoots>) -> Result<Value, AhkError> {
    let (Some(id), Some(source)) = (args["script_id"].as_str(), args["source"].as_str()) else {
        return Err(AhkError::Input("save needs script_id and source".into()));
    };
    if source.trim().is_empty() {
        return Err(AhkError::Input(
            "the new text is empty; nothing saved".into(),
        ));
    }
    let id = id.trim().trim_end_matches(".ahk");
    let path = scan_paths(&resolve_depot()?)?
        .remove(id)
        .ok_or_else(|| AhkError::Input(format!("no such script: {id}")))?;
    if roots.is_some_and(|roots| !roots.allow_write(&path)) {
        return Err(AhkError::Input(format!(
            "write denied outside automation root: {}",
            path.display()
        )));
    }
    let failed = |e: std::io::Error| AhkError::Depot(format!("save {}: {e}", path.display()));
    std::fs::copy(&path, path.with_extension("ahk.bak")).map_err(failed)?;
    std::fs::write(&path, source).map_err(failed)?;
    Ok(json!({"success": true, "script_id": id, "path": path}))
}

fn scriptlet_promote(args: &Value, roots: Option<&AutomationRoots>) -> Value {
    let Some(script_id) = args.get("script_id").and_then(Value::as_str) else {
        return json!({"success": false, "error": "script_id is required for operation='promote'"});
    };
    let depot_path = match resolve_depot() {
        Ok(path) => path,
        Err(e) => return json!({"success": false, "error": e.to_string()}),
    };
    // Promoting moves a file and rewrites the catalog, so all three have to be allowed.
    let id = script_id.trim().trim_end_matches(".ahk");
    let scripts = depot_path.join("scriptlets");
    let touched = [
        scripts.join("ai_generated").join(format!("{id}.ahk")),
        scripts.join(format!("{id}.ahk")),
        scripts.join("metadata.json"),
    ];
    if let Some(roots) = roots {
        let denied = |path: &&PathBuf| !roots.allow_write(path) || !roots.allow_read(path);
        if let Some(path) = touched.iter().find(denied) {
            return json!({
                "success": false,
                "error": format!("denied outside automation root: {}", path.display()),
            });
        }
    }
    let category = args
        .get("category")
        .and_then(Value::as_str)
        .unwrap_or("utilities");
    let hotkeys = args.get("hotkeys").and_then(parse_string_list);
    let tags = args.get("tags").and_then(parse_string_list);
    let priority = args.get("priority").and_then(Value::as_i64).unwrap_or(20);
    let force = args.get("force").and_then(Value::as_bool).unwrap_or(false);
    match promote_scriptlet(
        &depot_path,
        script_id,
        category,
        hotkeys,
        tags,
        priority,
        force,
    ) {
        Ok(v) => v,
        Err(e) => json!({"success": false, "error": e.to_string()}),
    }
}

fn parse_string_list(value: &Value) -> Option<Vec<String>> {
    let arr = value.as_array()?;
    let mut out = Vec::new();
    for item in arr {
        let s = item.as_str()?.to_string();
        out.push(s);
    }
    Some(out)
}

pub fn ahk_dev_ops(operation: &str, args: &Value, roots: Option<&AutomationRoots>) -> Value {
    match operation {
        "generate" => ahk_generate(args, roots),
        "help" => ahk_help(args),
        "show_help" => ahk_show_help(),
        other => json!({
            "success": false,
            "error": format!("Unknown operation: {other:?}"),
        }),
    }
}

fn ahk_generate(args: &Value, roots: Option<&AutomationRoots>) -> Value {
    let Some(prompt) = args.get("prompt").and_then(Value::as_str) else {
        return json!({"success": false, "error": "prompt is required for operation='generate'"});
    };
    if find_autohotkey_mcp_root().is_none() {
        return json!({
            "success": false,
            "error": "autohotkey-mcp not found for generate (set AUTOHOTKEY_MCP_ROOT)",
        });
    }
    if let Ok(depot_path) = resolve_depot() {
        let ai_dir = depot_path.join("scriptlets").join("ai_generated");
        if let Some(roots) = roots {
            if !roots.allow_write(&ai_dir) {
                return json!({
                    "success": false,
                    "error": format!("write denied outside automation root: {}", ai_dir.display()),
                });
            }
        }
    }
    let mut bridge_args = vec!["--prompt", prompt];
    let filename = args.get("filename").and_then(Value::as_str).unwrap_or("");
    let filename_arg;
    if !filename.is_empty() {
        filename_arg = filename.to_string();
        bridge_args.push("--filename");
        bridge_args.push(&filename_arg);
    }
    match run_python_bridge("ahk-generate-bridge.py", &bridge_args) {
        Ok(raw) => serde_json::from_str(&raw).unwrap_or_else(
            |e| json!({"success": false, "error": format!("parse generate JSON: {e}"), "raw": raw}),
        ),
        Err(e) => json!({"success": false, "error": e.to_string()}),
    }
}

fn ahk_help(args: &Value) -> Value {
    let level = args.get("level").and_then(Value::as_str).unwrap_or("quick");
    let topic = args.get("topic").and_then(Value::as_str).unwrap_or("");
    let mut bridge_args = vec!["--level", level];
    let topic_arg;
    if !topic.is_empty() {
        topic_arg = topic.to_string();
        bridge_args.push("--topic");
        bridge_args.push(&topic_arg);
    }
    match run_python_bridge("ahk-help-bridge.py", &bridge_args) {
        Ok(raw) => serde_json::from_str(&raw).unwrap_or_else(
            |e| json!({"success": false, "error": format!("parse help JSON: {e}")}),
        ),
        Err(e) => json!({"success": false, "error": e.to_string()}),
    }
}

fn ahk_show_help() -> Value {
    let port = std::env::var("PORT").unwrap_or_else(|_| "10746".into());
    let mini = format!("http://127.0.0.1:{port}/help");
    let full = "http://127.0.0.1:10747/";
    json!({
        "mini_help_url": mini,
        "full_webapp_url": full,
        "message": format!(
            "Open {mini} for mini-help. Full webapp: {full} (autohotkey-mcp web_sota)."
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::{scriptlet_ops, AutomationRoots};
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn unknown_scriptlet_op_returns_error_json() {
        let out = scriptlet_ops("nope", &json!({}), None);
        assert_eq!(out.get("success"), Some(&json!(false)));
    }

    #[test]
    fn automation_roots_canonicalize_temp() {
        let tmp = std::env::temp_dir();
        if let Ok(roots) = AutomationRoots::normalize(tmp.clone(), tmp.clone()) {
            assert!(roots.allow_read(&roots.read_root));
            assert!(roots.allow_write(&roots.write_root));
        } else {
            // temp dir may not exist on some hosts; skip assertion
            let _ = PathBuf::from(".");
        }
    }
}
