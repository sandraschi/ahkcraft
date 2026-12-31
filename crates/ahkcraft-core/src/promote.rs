//! Promote `ai_generated/*.ahk` into the live depot and `metadata.json`.

use crate::catalog::{save_plugin_entry, CatalogPlugin};
use crate::header::read_file_metadata;
use crate::lint::{lint_path, LintReport};
use crate::{catalog, AhkError};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn ai_generated_path(depot: &Path, script_id: &str) -> PathBuf {
    let id = script_id.trim().trim_end_matches(".ahk");
    depot
        .join("scriptlets")
        .join("ai_generated")
        .join(format!("{id}.ahk"))
}

fn needs_persistence_fix(code: &str) -> bool {
    code.contains("Hotkey(")
        && !code.contains("Persistent()")
        && !code.contains("SetTimer(")
        && !code.contains(".Show(")
}

fn apply_persistence_fix(code: &str) -> String {
    let mut lines: Vec<String> = code.split_inclusive('\n').map(String::from).collect();
    if lines.is_empty() {
        return "Persistent()\n".to_string();
    }
    let mut insert_at = lines.len();
    for (idx, line) in lines.iter().enumerate() {
        if line.trim().starts_with("#SingleInstance") {
            insert_at = idx + 1;
            break;
        }
    }
    if insert_at == lines.len() {
        for (idx, line) in lines.iter().enumerate() {
            if line.trim().starts_with("#Requires") {
                insert_at = idx + 1;
                break;
            }
        }
    }
    if insert_at == lines.len() {
        insert_at = 0;
    }
    lines.insert(insert_at, "Persistent()\n".to_string());
    lines.concat()
}

fn hotkey_token(hotkey: &str) -> String {
    hotkey.split_whitespace().next().unwrap_or("").to_string()
}

fn lint_has_errors(report: &LintReport) -> bool {
    report.findings.iter().any(|f| f.severity == "error")
}

pub fn promote_scriptlet(
    depot: &Path,
    script_id: &str,
    category: &str,
    hotkeys: Option<Vec<String>>,
    tags: Option<Vec<String>>,
    priority: i64,
    force: bool,
) -> Result<serde_json::Value, AhkError> {
    let id = script_id.trim().trim_end_matches(".ahk");
    if id.is_empty() || id.contains(['/', '\\', ':']) || id.contains("..") {
        return Err(AhkError::Input(format!("not a plain script name: {id:?}")));
    }
    let src_path = ai_generated_path(depot, id);
    let dest_path = depot.join("scriptlets").join(format!("{id}.ahk"));
    if !src_path.is_file() {
        return Ok(json!({
            "success": false,
            "error": format!("Not found in ai_generated/: {}", src_path.display()),
            "script_id": id,
        }));
    }
    if dest_path.exists() && !force {
        return Ok(json!({
            "success": false,
            "error": "A script of this name exists. Choose another name, or pass force=true to replace it.",
            "script_id": id,
        }));
    }

    let mut source = std::fs::read_to_string(&src_path)
        .map_err(|e| AhkError::Depot(format!("read {}: {e}", src_path.display())))?;
    let meta = read_file_metadata(&src_path);

    let mut persistence_fixed = false;
    if needs_persistence_fix(&source) {
        source = apply_persistence_fix(&source);
        persistence_fixed = true;
    }

    let declared_hotkeys = if let Some(list) = hotkeys {
        list
    } else if let Some(hk) = meta.get("hotkeys") {
        vec![hk.clone()]
    } else {
        Vec::new()
    };

    let plugins = catalog::load_plugins_map(depot)?;
    let mut collisions: HashMap<String, Vec<String>> = HashMap::new();
    for (plugin_id, entry) in &plugins {
        for hk in &entry.hotkeys {
            let token = hotkey_token(hk);
            if token.is_empty() {
                continue;
            }
            for declared in &declared_hotkeys {
                if hotkey_token(declared) == token {
                    collisions
                        .entry(token.clone())
                        .or_default()
                        .push(plugin_id.clone());
                }
            }
        }
    }
    if !collisions.is_empty() && !force {
        return Ok(json!({
            "success": false,
            "error": "Hotkey collision - choose different hotkeys, or pass force=true to override.",
            "script_id": id,
            "collisions": collisions,
        }));
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let temp = std::env::temp_dir().join(format!("ahkcraft-promote-{stamp}.ahk"));
    std::fs::write(&temp, &source)
        .map_err(|e| AhkError::Depot(format!("temp promote file: {e}")))?;
    let lint_result = lint_path(&temp);
    let _ = std::fs::remove_file(&temp);

    let lint_json = match &lint_result {
        Ok(report) if lint_has_errors(report) && !force => {
            return Ok(json!({
                "success": false,
                "error": "Lint errors - fix and retry, or pass force=true to override (not recommended).",
                "script_id": id,
                "lint": {"ok": false, "errors": report.findings.len()},
            }));
        }
        Ok(report) => json!({"ok": true, "findings": report.findings.len()}),
        Err(AhkError::Lint(m)) if m.contains("not found") => {
            json!({"ok": true, "skipped": true, "reason": m})
        }
        Err(e) => json!({"ok": true, "skipped": true, "reason": e.to_string()}),
    };

    if dest_path.exists() {
        std::fs::copy(&dest_path, dest_path.with_extension("ahk.bak"))
            .map_err(|e| AhkError::Depot(format!("back up {}: {e}", dest_path.display())))?;
    }
    std::fs::write(&dest_path, &source)
        .map_err(|e| AhkError::Depot(format!("write {}: {e}", dest_path.display())))?;
    std::fs::remove_file(&src_path)
        .map_err(|e| AhkError::Depot(format!("remove {}: {e}", src_path.display())))?;

    let name = meta
        .get("name")
        .cloned()
        .unwrap_or_else(|| id.replace('_', " "));
    let plugin = CatalogPlugin {
        name,
        version: meta
            .get("version")
            .cloned()
            .unwrap_or_else(|| "1.0.0".into()),
        description: meta.get("description").cloned().unwrap_or_default(),
        category: category.to_string(),
        author: meta
            .get("author")
            .cloned()
            .unwrap_or_else(|| "Sandra".into()),
        dependencies: Vec::new(),
        hotkeys: declared_hotkeys,
        enabled: true,
        priority,
        tags: tags.unwrap_or_default(),
    };
    save_plugin_entry(depot, id, &plugin)?;

    Ok(json!({
        "success": true,
        "script_id": id,
        "path": dest_path.display().to_string(),
        "persistence_auto_fixed": persistence_fixed,
        "lint": lint_json,
        "message": format!("Promoted {id} - now live in the dashboard, no restart needed."),
    }))
}
