//! Rust linter for `.ahk` files (T3R-a). Same rule families as legacy `ahk-lint`.

use crate::catalog;
use crate::lint_engine::{self, EngineIssue};
use crate::AhkError;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintFinding {
    pub path: String,
    pub line: u32,
    pub rule: String,
    pub message: String,
    pub severity: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintReport {
    pub label: String,
    pub findings: Vec<LintFinding>,
    pub files_with_issues: usize,
}

fn engine_to_findings(path_label: &str, issues: Vec<EngineIssue>) -> LintReport {
    let findings: Vec<LintFinding> = issues
        .into_iter()
        .map(|row| LintFinding {
            path: path_label.to_string(),
            line: row.line,
            rule: row.rule,
            message: row.message,
            severity: row.severity,
        })
        .collect();
    let files_with_issues = if findings.is_empty() { 0 } else { 1 };
    LintReport {
        label: path_label.to_string(),
        findings,
        files_with_issues,
    }
}

pub fn lint_source_text(path_label: &str, source: &str) -> LintReport {
    let issues = lint_engine::lint_source(source);
    engine_to_findings(path_label, issues)
}

pub fn lint_path(path: &Path) -> Result<LintReport, AhkError> {
    if path.is_file() {
        let source = fs::read_to_string(path)
            .map_err(|e| AhkError::Lint(format!("read {}: {e}", path.display())))?;
        Ok(lint_source_text(&path.display().to_string(), &source))
    } else if path.is_dir() {
        lint_directory(path)
    } else {
        Err(AhkError::Lint(format!(
            "not a file or directory: {}",
            path.display()
        )))
    }
}

fn lint_directory(root: &Path) -> Result<LintReport, AhkError> {
    let mut paths = Vec::new();
    collect_ahk_files(root, &mut paths)?;
    paths.sort();
    let label = root.display().to_string();
    let mut findings = Vec::new();
    let mut files_with_issues = 0usize;
    for file in paths {
        let source = fs::read_to_string(&file)
            .map_err(|e| AhkError::Lint(format!("read {}: {e}", file.display())))?;
        let file_label = file.display().to_string();
        let issues = lint_engine::lint_source(&source);
        if issues.is_empty() {
            continue;
        }
        files_with_issues += 1;
        for row in issues {
            findings.push(LintFinding {
                path: file_label.clone(),
                line: row.line,
                rule: row.rule,
                message: row.message,
                severity: row.severity,
            });
        }
    }
    Ok(LintReport {
        label,
        findings,
        files_with_issues,
    })
}

fn collect_ahk_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), AhkError> {
    let entries = fs::read_dir(dir)
        .map_err(|e| AhkError::Lint(format!("read dir {}: {e}", dir.display())))?;
    for entry in entries {
        let entry = entry.map_err(|e| AhkError::Lint(format!("dir entry: {e}")))?;
        // As in the catalog: no links.
        if entry.file_type().is_ok_and(|kind| kind.is_symlink()) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_ahk_files(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("ahk") {
            out.push(path);
        }
    }
    Ok(())
}

pub fn lint_editor_buffer(source_label: &str, body: &str) -> Result<LintReport, AhkError> {
    Ok(lint_source_text(source_label, body))
}

pub fn lint_scriptlet(depot: &Path, script_id: &str) -> Result<LintReport, AhkError> {
    let path = catalog::scriptlet_path(depot, script_id);
    if !path.is_file() {
        return Err(AhkError::Lint(format!(
            "script not found: {}",
            path.display()
        )));
    }
    lint_path(&path)
}

pub fn lint_scriptlets_tree(depot: &Path) -> Result<LintReport, AhkError> {
    let dir = depot.join("scriptlets");
    if !dir.is_dir() {
        return Err(AhkError::Lint(format!("missing {}", dir.display())));
    }
    lint_path(&dir)
}

#[cfg(test)]
mod tests {
    use super::lint_source_text;

    #[test]
    fn rust_linter_finds_gosub_in_buffer() {
        let report = lint_source_text("buf.ahk", "Gosub, X");
        assert!(report.findings.iter().any(|f| f.rule == "W007"));
    }
}
