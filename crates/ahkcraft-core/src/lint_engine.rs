//! Pure Rust port of `autohotkey-linter` checks (regex mode, no Lark/LSP).

use regex::Regex;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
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
        let visible_len = line.trim_end_matches('\r').chars().count();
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

/// Variables that are only ever assigned, with the byte position of the first time. AutoHotkey
/// ignores case. A property (`gui.Title := x`) is no variable: setting it does something.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Code,
    /// Inside round or square brackets: parameters with a default, conditions.
    Bracket,
    Text,
    Comment,
}

/// What each byte of `source` belongs to.
fn parts(source: &str) -> Vec<Part> {
    let mut out = Vec::with_capacity(source.len());
    let mut quote = None;
    let (mut in_block, mut in_section) = (false, false);
    let mut depth = 0_usize;
    let mut lines = source.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim_start();
        if in_block || (quote.is_none() && trimmed.starts_with("/*")) {
            in_block = !line.trim_end().ends_with("*/") && !trimmed.starts_with("*/");
            out.resize(out.len() + line.len(), Part::Comment);
            continue;
        }
        // Lines in brackets that continue a text: quotes mean nothing there.
        if in_section && !trimmed.starts_with(')') {
            out.resize(out.len() + line.len(), Part::Text);
            continue;
        }
        in_section = false;
        let (mut before, mut escaped, mut comment) = (' ', false, false);
        for c in line.chars() {
            let part = if comment {
                Part::Comment
            } else if let Some(end) = quote {
                if c == end && !escaped {
                    quote = None;
                }
                escaped = c == '`' && !escaped;
                Part::Text
            } else {
                match c {
                    ';' if before.is_whitespace() => comment = true,
                    '"' | '\'' => quote = Some(c),
                    '(' | '[' => depth += 1,
                    ')' | ']' => depth = depth.saturating_sub(1),
                    _ => {}
                }
                match (comment, quote.is_some(), depth) {
                    (true, ..) => Part::Comment,
                    (_, true, _) => Part::Text,
                    (.., 0) => Part::Code,
                    _ => Part::Bracket,
                }
            };
            before = c;
            out.resize(out.len() + c.len_utf8(), part);
        }
        if quote.is_some() {
            in_section = lines
                .peek()
                .is_some_and(|next| next.trim_start().starts_with('('));
            if !in_section {
                quote = None;
            }
        }
    }
    out
}

/// Variables that are set and never read. Parameters with a default are left out, as are
/// `global` and `static` ones: another file may read those. A name in a text counts as read,
/// because it may be put together from there.
fn unread_variables(source: &str) -> Vec<(&str, usize)> {
    let Some(words) = compile_re(r"\w+") else {
        return Vec::new();
    };
    let parts = parts(source);
    let mut first_set = HashMap::new();
    let mut read = HashSet::new();
    for word in words.find_iter(source) {
        let name = word.as_str().to_lowercase();
        let part = parts[word.start()];
        let before = &source[..word.start()];
        let is_set = matches!(part, Part::Code | Part::Bracket)
            && source[word.end()..].trim_start().starts_with(":=")
            && !before.ends_with('.');
        if part == Part::Comment || name == "global" || name == "static" {
            continue;
        }
        let last = before.split_whitespace().next_back().unwrap_or_default();
        let is_shared = ["global", "static"]
            .iter()
            .any(|w| last.eq_ignore_ascii_case(w));
        if is_set && !name.starts_with("a_") {
            if part == Part::Code && !is_shared {
                first_set
                    .entry(name)
                    .or_insert((word.as_str(), word.start()));
            }
        } else {
            read.insert(name);
        }
    }
    first_set.retain(|name, _| !read.contains(name));
    let mut unread: Vec<_> = first_set.into_values().collect();
    unread.sort_by_key(|(_, position)| *position);
    unread
}

fn check_dead_code(source: &str) -> Vec<EngineIssue> {
    let mut issues = Vec::new();
    let lines: Vec<&str> = source.lines().collect();
    for (name, position) in unread_variables(source) {
        issues.push(issue(
            "S020",
            "dead_code",
            format!("Variable '{name}' assigned but never read"),
            line_number(source, position),
        ));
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

    /// An assignment is no use of the variable, case does not matter, and a property is no variable.
    #[test]
    fn s020_reports_variables_that_are_only_set() {
        let sample = "Spare := 1\nCount := 2\nMsgBox(count)\nwindow := Gui()\nwindow.Title := 3\n";
        let unread: Vec<_> = lint_source(sample)
            .into_iter()
            .filter(|i| i.rule == "S020")
            .map(|i| i.line)
            .collect();
        assert_eq!(unread, [1]);
    }

    /// Comments, texts, parameters and shared variables are no unread variables.
    #[test]
    fn s020_leaves_out_what_is_no_variable() {
        let sample = concat!(
            "; debug := true\n/*\nold := 1\n*/\nMsgBox(\"write x := 5\")\n",
            "note := \"\n(\nspeed := 3 \"quoted\"\n)\"\nMsgBox(note)\n",
            "Click(ctrl := \"\", info := 1) {\n}\nglobal Version := 2\n",
            "quoted := 'a `'b := 1'\nMsgBox(quoted)\nSpare := 1 ; Spare is not read here\n"
        );
        let unread: Vec<_> = lint_source(sample)
            .into_iter()
            .filter(|i| i.rule == "S020")
            .map(|i| i.message)
            .collect();
        assert_eq!(unread, ["Variable 'Spare' assigned but never read"]);
    }

    /// The limit counts characters: an umlaut is one, not two.
    #[test]
    fn s012_counts_characters() {
        let long = |line: String| lint_source(&line).iter().any(|i| i.rule == "S012");
        assert!(!long("\u{fc}".repeat(120)));
        assert!(long("\u{fc}".repeat(121)));
    }
}
