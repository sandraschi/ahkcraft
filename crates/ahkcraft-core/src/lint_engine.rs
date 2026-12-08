//! Pure Rust port of `autohotkey-linter` checks (regex mode, no Lark/LSP).

use regex::Regex;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::OnceLock;

fn compile_re(pattern: &str) -> Option<Regex> {
    Regex::new(pattern).ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineIssue {
    pub rule: String,
    pub message: String,
    pub line: u32,
    pub severity: String,
}

static COMMAND_RULES: OnceLock<Vec<CommandRule>> = OnceLock::new();

struct CommandRule {
    rule_id: String,
    message: String,
    regex: Regex,
}

fn load_command_rules() -> &'static [CommandRule] {
    COMMAND_RULES.get_or_init(|| {
        let mut out = Vec::new();
        let Ok(root) = serde_json::from_str::<Value>(include_str!("../rules/v1_to_v2.json")) else {
            return out;
        };
        let Some(categories) = root.as_object() else {
            return out;
        };
        for commands in categories.values() {
            let Some(cmds) = commands.as_object() else {
                continue;
            };
            for (cmd_name, rule) in cmds {
                if let Some(msg) = rule.as_str() {
                    let Ok(re) = Regex::new(&format!(r"\b{}\b", regex::escape(cmd_name))) else {
                        continue;
                    };
                    out.push(CommandRule {
                        rule_id: format!("V1_{cmd_name}"),
                        message: msg.to_string(),
                        regex: re,
                    });
                    continue;
                }
                let Some(map) = rule.as_object() else {
                    continue;
                };
                if map.contains_key("handler") {
                    continue;
                }
                let Some(to) = map.get("to").and_then(Value::as_str) else {
                    continue;
                };
                let pattern = format!(r"(?m)^\s*{},", regex::escape(cmd_name));
                let Ok(re) = Regex::new(&pattern) else {
                    continue;
                };
                out.push(CommandRule {
                    rule_id: format!("V1_{cmd_name}"),
                    message: format!("Use v2 function syntax: {to}"),
                    regex: re,
                });
            }
        }
        out
    })
}

const FUNCTION_RENAMES: &[(&str, &str)] = &[
    ("Asc", "Ord"),
    ("ComObjCreate", "ComObject"),
    ("ComObjParameter", "ComValue"),
    ("ComObjFlags", "ComValue"),
    ("ComObjActive", "ComObject"),
    ("Exception", "Error"),
    ("RegisterCallback", "CallbackCreate"),
    ("LV_Add", "ListView.Add"),
    ("LV_Delete", "ListView.Delete"),
    ("LV_GetCount", "ListView.GetCount"),
    ("LV_GetNext", "ListView.GetNext"),
    ("LV_GetText", "ListView.GetText"),
    ("LV_Modify", "ListView.Modify"),
    ("LV_ModifyCol", "ListView.ModifyCol"),
    ("LV_Insert", "ListView.Insert"),
    ("LV_DeleteCol", "ListView.DeleteCol"),
    ("LV_InsertCol", "ListView.InsertCol"),
    ("LV_SetImageList", "ListView.SetImageList"),
    ("TV_Add", "TreeView.Add"),
    ("TV_Delete", "TreeView.Delete"),
    ("TV_GetChild", "TreeView.GetChild"),
    ("TV_GetCount", "TreeView.GetCount"),
    ("TV_GetNext", "TreeView.GetNext"),
    ("TV_GetParent", "TreeView.GetParent"),
    ("TV_GetPrev", "TreeView.GetPrev"),
    ("TV_GetSelection", "TreeView.GetSelection"),
    ("TV_GetText", "TreeView.GetText"),
    ("TV_Modify", "TreeView.Modify"),
    ("TV_SetImageList", "TreeView.SetImageList"),
    ("SB_SetIcon", "StatusBar.SetIcon"),
    ("SB_SetParts", "StatusBar.SetParts"),
    ("SB_SetText", "StatusBar.SetText"),
    ("VarSetCapacity", "Buffer"),
];

struct V1Pattern {
    rule_id: &'static str,
    pattern: &'static str,
    message: &'static str,
}

const V1_PATTERNS: &[V1Pattern] = &[
    V1Pattern {
        rule_id: "W001",
        pattern: r"\bRandom\s*,\s*(\w+)",
        message: "Use var := Random() instead of Random, var",
    },
    V1Pattern {
        rule_id: "W002",
        pattern: r"\bStringSplit\s*,\s*(\w+)\s*,\s*(\w+)\s*,\s*(\w+)",
        message: "Use StrSplit() instead of StringSplit",
    },
    V1Pattern {
        rule_id: "W003",
        pattern: r"Gui\s*,\s*Add\s*,\s*(\w+)",
        message: "Use gui.Add() instead of Gui, Add",
    },
    V1Pattern {
        rule_id: "W004",
        pattern: r"\bIfEqual\s*(\w+)\s*,\s*(\w+)",
        message: "Use if (var = val) instead of IfEqual",
    },
    V1Pattern {
        rule_id: "W005",
        pattern: r"\bFileRead\s*,\s*(\w+)\s*,\s*(\w+)",
        message: "Use var := FileRead() instead of FileRead, var",
    },
    V1Pattern {
        rule_id: "W006",
        pattern: r"\bFormatTime\s*,\s*(\w+)",
        message: "Use var := FormatTime() instead of FormatTime, var",
    },
    V1Pattern {
        rule_id: "W007",
        pattern: r"\bGosub\b",
        message: "Use function call instead of Gosub",
    },
    V1Pattern {
        rule_id: "W008",
        pattern: r"%(\w+)%",
        message: "Use bare variable name instead of %var%",
    },
    V1Pattern {
        rule_id: "W009",
        pattern: r"Menu\s*,\s*Tray\s*,\s*(\w+)",
        message: "Use A_TrayMenu instead of Menu, Tray",
    },
    V1Pattern {
        rule_id: "W010",
        pattern: r"SetTimer\s*,\s*(\w+)\s*,\s*(-?\d+)",
        message: "Use SetTimer(Func, period) instead of SetTimer, Label",
    },
];

fn line_number(source: &str, byte_index: usize) -> u32 {
    (source[..byte_index].bytes().filter(|b| *b == b'\n').count() as u32) + 1
}

fn issue(rule: &str, check: &str, message: impl Into<String>, line: u32) -> EngineIssue {
    let severity = match check {
        "style" | "dead_code" => "warning",
        _ => "error",
    };
    EngineIssue {
        rule: rule.to_string(),
        message: message.into(),
        line,
        severity: severity.to_string(),
    }
}

struct Suppression {
    line: u32,
    rules: Vec<String>,
}

fn collect_suppressions(source: &str) -> Vec<Suppression> {
    let Some(disable_next) = compile_re(r";\s*@ahk-lint-disable-next-line\s+(\S+)") else {
        return Vec::new();
    };
    let Some(disable_line) = compile_re(r";\s*@ahk-lint-(?:ignore|disable)\s+(\S+)") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let ln = (i as u32) + 1;
        if let Some(caps) = disable_next.captures(line) {
            let rules: Vec<String> = caps[1].split(',').map(String::from).collect();
            out.push(Suppression {
                line: ln + 1,
                rules,
            });
        }
        if let Some(caps) = disable_line.captures(line) {
            let rules: Vec<String> = caps[1].split(',').map(String::from).collect();
            out.push(Suppression { line: ln, rules });
        }
    }
    out
}

fn is_suppressed(iss: &EngineIssue, suppressions: &[Suppression]) -> bool {
    for s in suppressions {
        if s.line == iss.line
            && (s.rules.iter().any(|r| r == "all") || s.rules.iter().any(|r| r == &iss.rule))
        {
            return true;
        }
    }
    false
}

fn check_v1_syntax(source: &str) -> Vec<EngineIssue> {
    let lines: Vec<&str> = source.lines().collect();
    let mut issues = Vec::new();
    for pat in V1_PATTERNS {
        let Ok(re) = Regex::new(pat.pattern) else {
            continue;
        };
        for m in re.find_iter(source) {
            let line = line_number(source, m.start());
            if pat.rule_id == "W008" {
                let idx = (line as usize).saturating_sub(1);
                if idx < lines.len() && lines[idx].trim().starts_with("#Include") {
                    continue;
                }
            }
            issues.push(issue(pat.rule_id, "v1_syntax", pat.message, line));
        }
    }
    issues
}

fn check_command_rules(source: &str) -> Vec<EngineIssue> {
    let mut issues = Vec::new();
    for rule in load_command_rules() {
        for m in rule.regex.find_iter(source) {
            issues.push(issue(
                &rule.rule_id,
                "v1_syntax",
                rule.message.clone(),
                line_number(source, m.start()),
            ));
        }
    }
    issues
}

fn check_function_renames(source: &str) -> Vec<EngineIssue> {
    let mut issues = Vec::new();
    for (v1, v2) in FUNCTION_RENAMES {
        let Ok(re) = Regex::new(&format!(r"\b{}\s*\(", regex::escape(v1))) else {
            continue;
        };
        for m in re.find_iter(source) {
            let rule_id = format!("V1_FUNC_{v1}");
            let msg = format!("Use {v2}() instead of {v1}()");
            issues.push(issue(
                rule_id.as_str(),
                "v1_syntax",
                msg,
                line_number(source, m.start()),
            ));
        }
    }
    issues
}

fn check_old_object_model(source: &str) -> Vec<EngineIssue> {
    let mut issues = Vec::new();
    let Some(pseudo) = compile_re(r"(\w+)%(\w+)%") else {
        return issues;
    };
    for m in pseudo.captures_iter(source) {
        issues.push(issue(
            "V1_PSEUDO_ARRAY",
            "v1_syntax",
            format!("Use {}[{}] instead of {}%{}%", &m[1], &m[2], &m[1], &m[2]),
            line_number(source, m.get(0).map(|x| x.start()).unwrap_or(0)),
        ));
    }
    let Some(has_key) = compile_re(r"\.HasKey\(") else {
        return issues;
    };
    for m in has_key.find_iter(source) {
        issues.push(issue(
            "V1_HASKEY",
            "v1_syntax",
            "Use obj.Has(key) instead of obj.HasKey(key)",
            line_number(source, m.start()),
        ));
    }
    let Some(com_param) = compile_re(r"\bComObjParameter\(") else {
        return issues;
    };
    for m in com_param.find_iter(source) {
        issues.push(issue(
            "V1_COMOBJ_PARAM",
            "v1_syntax",
            "Use ComValue() instead of ComObjParameter()",
            line_number(source, m.start()),
        ));
    }
    issues
}

fn check_style(source: &str) -> Vec<EngineIssue> {
    let mut issues = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let ln = (i as u32) + 1;
        let stripped = line.trim();
        if line.contains('\t') && !stripped.starts_with(';') {
            issues.push(issue("S010", "style", "Use spaces instead of tabs", ln));
        }
        if line != line.trim_end() && !stripped.starts_with(';') {
            issues.push(issue("S011", "style", "Remove trailing whitespace", ln));
        }
        let visible_len = line.trim_end_matches('\r').len();
        if visible_len > 120 && !stripped.starts_with(';') {
            issues.push(issue(
                "S012",
                "style",
                format!("Line too long ({visible_len} chars, max 120)"),
                ln,
            ));
        }
    }
    issues
}

fn inside_try(source: &str, line_num: u32) -> bool {
    let lines: Vec<&str> = source.lines().collect();
    let mut depth = 0i32;
    let mut in_try = false;
    for line in lines.iter().take(line_num as usize) {
        let stripped = line.trim();
        if stripped.starts_with("try") && stripped.ends_with('{') {
            in_try = true;
            depth += 1;
        } else if stripped.starts_with("try ") || stripped == "try" {
            in_try = true;
        } else if stripped.contains('{') && in_try {
            depth += stripped.matches('{').count() as i32 - stripped.matches('}').count() as i32;
        } else if stripped.contains('}') && in_try {
            depth -= stripped.matches('}').count() as i32;
            if depth <= 0 {
                in_try = false;
            }
        } else if stripped.starts_with("catch") || stripped.starts_with("finally") {
            in_try = true;
        }
    }
    in_try
}

fn check_safety(source: &str) -> Vec<EngineIssue> {
    let mut issues = Vec::new();
    let Some(requires) = compile_re(r"(?i)#Requires\s+AutoHotkey") else {
        return issues;
    };
    if !requires.is_match(source) {
        issues.push(issue(
            "S005",
            "safety",
            "Missing #Requires AutoHotkey v2.0+ directive",
            1,
        ));
    }
    let Some(single) = compile_re(r"(?i)#SingleInstance") else {
        return issues;
    };
    if !single.is_match(source) {
        issues.push(issue("S005", "safety", "Missing #SingleInstance Force", 1));
    }
    let Some(io) = compile_re(r"\b(FileRead|FileOpen|FileAppend|FileDelete|FileMove)\b") else {
        return issues;
    };
    for m in io.find_iter(source) {
        let after = source
            .get(m.end()..)
            .unwrap_or("")
            .chars()
            .take(3)
            .collect::<String>();
        if after.starts_with('(') {
            continue;
        }
        let ln = line_number(source, m.start());
        if !inside_try(source, ln) {
            issues.push(issue(
                "S003",
                "safety",
                format!("{} without try/catch", &source[m.start()..m.end()]),
                ln,
            ));
        }
    }
    issues
}

fn find_assignments(source: &str) -> HashSet<String> {
    let Some(re) = compile_re(r"(\w+)\s*:=") else {
        return HashSet::new();
    };
    let skip = [
        "if", "for", "while", "try", "catch", "global", "static", "return", "throw", "else",
    ];
    let mut out = HashSet::new();
    for caps in re.captures_iter(source) {
        let name = caps[1].to_string();
        let lower = name.to_lowercase();
        if !skip.contains(&lower.as_str()) {
            out.insert(name);
        }
    }
    out
}

fn find_references(source: &str) -> HashSet<String> {
    let Some(re) = compile_re(r"\b(\w+)\b") else {
        return HashSet::new();
    };
    let skip = [
        "if", "for", "while", "try", "catch", "global", "static", "return", "throw", "else",
        "true", "false", "null", "and", "or", "not", "in", "is", "has",
    ];
    let builtins = [
        "A_Index",
        "A_LoopField",
        "A_TickCount",
        "A_Now",
        "A_ScriptDir",
        "A_ScriptName",
        "A_WorkingDir",
        "A_LineNumber",
        "A_ThisFunc",
        "A_Gui",
        "A_GuiControl",
        "A_EventInfo",
        "A_PriorKey",
        "A_PID",
        "A_ProcessName",
        "A_ProcessPath",
    ];
    let mut out = HashSet::new();
    for caps in re.captures_iter(source) {
        let name = caps[1].to_string();
        let lower = name.to_lowercase();
        if skip.contains(&lower.as_str()) {
            continue;
        }
        if builtins.contains(&name.as_str()) {
            continue;
        }
        out.insert(name);
    }
    out
}

fn check_dead_code(source: &str) -> Vec<EngineIssue> {
    let mut issues = Vec::new();
    let assigned = find_assignments(source);
    let referenced = find_references(source);
    let lines: Vec<&str> = source.lines().collect();
    for var in assigned {
        if referenced.contains(&var) || var.starts_with("A_") {
            continue;
        }
        for (i, line) in lines.iter().enumerate() {
            if line.contains(":=") && line.contains(&var) {
                issues.push(issue(
                    "S020",
                    "dead_code",
                    format!("Variable '{var}' assigned but never read"),
                    (i as u32) + 1,
                ));
                break;
            }
        }
    }
    for (i, line) in lines.iter().enumerate() {
        let stripped = line.trim();
        if stripped.starts_with("return")
            || stripped.starts_with("ExitApp")
            || stripped.starts_with("Exit")
        {
            for (j, next_line) in lines.iter().enumerate().skip(i + 1).take(4) {
                let next = next_line.trim();
                if next.is_empty() || next.starts_with(';') {
                    continue;
                }
                if !next.starts_with('}') && !next.starts_with('#') {
                    issues.push(issue(
                        "S021",
                        "dead_code",
                        "Unreachable code after return",
                        (j as u32) + 1,
                    ));
                }
                break;
            }
        }
    }
    issues
}

pub fn lint_source(source: &str) -> Vec<EngineIssue> {
    let suppressions = collect_suppressions(source);
    let mut all = Vec::new();
    all.extend(check_v1_syntax(source));
    all.extend(check_safety(source));
    all.extend(check_style(source));
    all.extend(check_dead_code(source));
    all.extend(check_command_rules(source));
    all.extend(check_function_renames(source));
    all.extend(check_old_object_model(source));
    all.into_iter()
        .filter(|iss| !is_suppressed(iss, &suppressions))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{lint_source, load_command_rules};

    #[test]
    fn loads_command_rules_table() {
        assert!(!load_command_rules().is_empty());
    }

    #[test]
    fn w007_flags_gosub() {
        let issues = lint_source("Gosub, MyLabel");
        assert!(issues.iter().any(|i| i.rule == "W007"));
    }

    #[test]
    fn v1_comma_command_detected() {
        let sample = "#Requires AutoHotkey v2.0\n#SingleInstance Force\nEnvAdd, x, 1\n";
        let issues = lint_source(sample);
        assert!(issues.iter().any(|i| i.rule == "V1_EnvAdd"));
    }
}
