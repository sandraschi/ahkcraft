//! Scripts from choices: what starts it, what it does, where it counts.
//!
//! Simple scripts are put together from building blocks, without a language model. With wishes in
//! the user's own words, the model on this PC gets that script as its starting point.

use crate::catalog::{catalog_from_depot, scan_paths};
use crate::generate::{ask_model, generate, target, write_script};
use crate::header::read_file_metadata;
use crate::{lint_source_text, resolve_depot, AhkError, AutomationRoots};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MAX_TEXT: usize = 4000;

/// Keys that have a name, as AutoHotkey writes it.
const NAMED_KEYS: &[&str] = &[
    "Space",
    "Enter",
    "Tab",
    "Escape",
    "Backspace",
    "Insert",
    "Delete",
    "Home",
    "End",
    "PgUp",
    "PgDn",
    "Left",
    "Right",
    "Up",
    "Down",
];

/// What "arrange the window" can do.
pub const WINDOW_PARTS: &[&str] = &["left", "right", "maximize", "minimize", "on top"];

fn wrong(text: impl Into<String>) -> AhkError {
    AhkError::Input(text.into())
}

/// A key combination.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    /// As AutoHotkey writes it, `^!j`. Always in the same order, so two can be compared.
    pub ahk: String,
    /// As people write it, `Ctrl+Alt+J`.
    pub shown: String,
}

impl Keys {
    /// Reads `Ctrl+Alt+J` and `^!j`.
    pub fn read(text: &str) -> Result<Self, AhkError> {
        let text = text.trim();
        let plain = text.trim_start_matches(['^', '!', '+', '#']);
        let signs = &text[..text.len() - plain.len()];
        let mut held = [false; 4];
        for sign in signs.chars() {
            held["^!+#".find(sign).unwrap_or_default()] = true;
        }
        let mut parts: Vec<&str> = plain.split('+').map(str::trim).collect();
        let key = parts.pop().unwrap_or_default();
        for part in parts {
            let place = match part.to_lowercase().as_str() {
                "ctrl" | "control" | "strg" => 0,
                "alt" => 1,
                "shift" => 2,
                "win" | "windows" => 3,
                _ => return Err(wrong(format!("not a key to hold: {part:?}"))),
            };
            held[place] = true;
        }
        let key = key_name(key).ok_or_else(|| {
            wrong(format!(
                "not a key: {key:?}. Write it like Ctrl+Alt+J or Win+F5"
            ))
        })?;
        let function = key.len() > 1 && key.starts_with('F');
        if !(held[0] || held[1] || held[3] || function) {
            return Err(wrong(
                "add Ctrl, Alt or Win: without it the key could not be typed any more",
            ));
        }
        let mut shown = String::new();
        let mut ahk = String::new();
        for (held, sign, name) in [
            (held[0], '^', "Ctrl+"),
            (held[1], '!', "Alt+"),
            (held[2], '+', "Shift+"),
            (held[3], '#', "Win+"),
        ] {
            if held {
                ahk.push(sign);
                shown.push_str(name);
            }
        }
        shown.push_str(&key);
        ahk.push_str(&if key.len() == 1 {
            key.to_lowercase()
        } else {
            key
        });
        if ["#l", "^!Delete"].contains(&ahk.as_str()) {
            return Err(wrong(format!("Windows keeps {shown} for itself")));
        }
        Ok(Self { ahk, shown })
    }

    /// Windows sees AltGr as Ctrl+Alt. On a German keyboard these keys type @, the euro sign, the
    /// micro sign, brackets and braces that way.
    pub fn types_a_character(&self) -> bool {
        let key = self.ahk.strip_prefix("^!").unwrap_or_default();
        key.len() == 1 && "qem237890".contains(key)
    }
}

fn key_name(key: &str) -> Option<String> {
    let upper = key.to_uppercase();
    if key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Some(upper);
    }
    let number = upper.strip_prefix('F').and_then(|n| n.parse::<u8>().ok());
    if let Some(number) = number.filter(|n| (1..=24).contains(n)) {
        return Some(format!("F{number}"));
    }
    let long = match upper.as_str() {
        "ESC" => "Escape",
        "DEL" => "Delete",
        "INS" => "Insert",
        "RETURN" => "Enter",
        "PAGEUP" => "PgUp",
        "PAGEDOWN" => "PgDn",
        _ => key,
    };
    NAMED_KEYS
        .iter()
        .find(|name| name.eq_ignore_ascii_case(long))
        .map(ToString::to_string)
}

/// Key combinations that scripts of the library use, with the names of the scripts.
pub fn keys_in_use(depot: &Path) -> Result<BTreeMap<String, Vec<String>>, AhkError> {
    let mut used: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut add = |list: &str, name: &str| {
        for item in list.split(',') {
            // "^!z boss key": the words behind the keys are a remark.
            let first = item.split_whitespace().next().unwrap_or_default();
            if let Ok(keys) = Keys::read(first) {
                let names = used.entry(keys.ahk).or_default();
                if !names.iter().any(|known| known == name) {
                    names.push(name.to_string());
                }
            }
        }
    };
    let pattern = |text: &str| Regex::new(text).map_err(|e| wrong(e.to_string()));
    let call = pattern(r#"(?m)^[^;\n]*\bHotkey\(\s*"([^"]+)""#)?;
    let label = pattern(r"(?m)^[ \t]*([^\s:;,]+(?:[ \t]*&[ \t]*[^\s:;,]+)?)::")?;
    let paths = scan_paths(depot)?;
    for row in catalog_from_depot(depot)? {
        add(&row.hotkeys, &row.name);
        // The catalog does not name all keys, and drafts are not in it.
        let Some(path) = paths.get(&row.id) else {
            continue;
        };
        if let Some(list) = read_file_metadata(path).get("hotkeys") {
            add(list, &row.name);
        }
        let bytes = std::fs::read(path).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        for found in call.captures_iter(&text).chain(label.captures_iter(&text)) {
            // Signs in front that change how the key acts, not which key it is.
            add(found[1].trim_start_matches(['~', '$', '*']), &row.name);
        }
    }
    Ok(used)
}

/// Programs to offer in the form, as name and path: the craft apps on this PC and a few of Windows.
pub fn known_programs() -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let roots = [
        std::env::var_os("ProgramFiles").map(PathBuf::from),
        std::env::var_os("LOCALAPPDATA").map(|path| PathBuf::from(path).join("Programs")),
    ];
    for root in roots.into_iter().flatten() {
        for folder in craft_folders(&root) {
            found.extend(craft_app(&folder));
            // AniCraft sits inside ArtCraft.
            found.extend(craft_folders(&folder).iter().filter_map(|f| craft_app(f)));
        }
    }
    found.sort();
    // Of two installs with one name, the one for all users.
    found.dedup_by(|later, first| later.0 == first.0);
    for (name, file) in [("Notepad", "notepad.exe"), ("Paint", "mspaint.exe")] {
        found.push((name.into(), file.into()));
    }
    found
}

/// With a capital C, which leaves out Minecraft.
fn craft_folders(root: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(root).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.file_name().to_string_lossy().contains("Craft"))
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect()
}

fn craft_app(folder: &Path) -> Option<(String, String)> {
    let name = folder.file_name()?.to_str()?;
    let stem = name.to_lowercase().replace(' ', "-");
    [format!("{stem}.exe"), format!("{stem}-app.exe")]
        .iter()
        .map(|file| folder.join(file))
        .find(|path| path.is_file())
        .map(|path| (name.to_string(), path.display().to_string()))
}

/// A text as an AutoHotkey literal. Nothing in it can end the literal or start a comment.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.replace("\r\n", "\n").chars() {
        match c {
            '`' => out.push_str("``"),
            '"' => out.push_str("`\""),
            ';' => out.push_str("`;"),
            '\n' => out.push_str("`n"),
            '\t' => out.push_str("`t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A path without the characters that no Windows path has. A quote would start another program.
fn plain_path(value: &str) -> Result<&Path, AhkError> {
    let inner = value.trim_matches('"');
    if inner.contains(['<', '>', '|', '"', '?', '*']) || inner.chars().any(char::is_control) {
        return Err(wrong(format!("not a path: {value}")));
    }
    Ok(Path::new(inner))
}

/// One line for a comment.
fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().take(200).collect()
}

struct Plan {
    name: String,
    code: String,
    marks: Vec<String>,
    keys: Option<Keys>,
}

/// What starts the script.
struct Trigger {
    /// Beginning of the sentence that describes the script.
    when: String,
    line: String,
    /// Forms of the trigger in code. A script without any of them starts with something else.
    marks: Vec<String>,
    keys: Option<Keys>,
}

fn trigger(kind: &str, value: &str, action: &str, text: &str) -> Result<Trigger, AhkError> {
    Ok(match kind {
        "keys" => {
            let keys = Keys::read(value)?;
            Trigger {
                when: keys.shown.clone(),
                line: format!("Hotkey({}, Action)", quoted(&keys.ahk)),
                marks: vec![quoted(&keys.ahk), format!("{}::", keys.ahk)],
                keys: Some(keys),
            }
        }
        "typed" => {
            // AutoHotkey counts like Windows does.
            let count = value.encode_utf16().count();
            if !(2..=40).contains(&count) || value.chars().any(|c| c.is_whitespace()) {
                return Err(wrong(
                    "the abbreviation needs 2 to 40 characters without spaces",
                ));
            }
            // Replacing text is built into AutoHotkey. T: no key names in the text. C1: MFG does
            // not turn it into capitals.
            let line = if action == "insert" {
                format!(
                    "Hotstring({}, {})",
                    quoted(&format!(":C1T:{value}")),
                    quoted(text)
                )
            } else {
                format!("Hotstring({}, Action)", quoted(&format!("::{value}")))
            };
            Trigger {
                when: format!("Typing {value} and a space"),
                line,
                marks: vec![format!(":{}", &quoted(value)[1..]), format!(":{value}::")],
                keys: None,
            }
        }
        "timer" => {
            let minutes = value.parse::<u32>().ok();
            let minutes = minutes
                .filter(|m| (1..=1440).contains(m))
                .ok_or_else(|| wrong("the timer needs whole minutes, 1 to 1440"))?;
            Trigger {
                when: match minutes {
                    1 => "Every minute it".into(),
                    _ => format!("Every {minutes} minutes it"),
                },
                line: format!("SetTimer(Action, {minutes} * 60000)"),
                marks: vec![format!("{minutes} * 60000"), (minutes * 60000).to_string()],
                keys: None,
            }
        }
        "start" => Trigger {
            when: "When started it".into(),
            line: "Action()".into(),
            marks: Vec::new(),
            keys: None,
        },
        _ => return Err(wrong("trigger is one of keys, typed, timer, start")),
    })
}

/// What the script does, as the rest of the describing sentence and the code of `Action`.
fn action(kind: &str, value: &str, name: &str, look: bool) -> Result<(String, String), AhkError> {
    if value.is_empty() && kind != "other" {
        return Err(wrong(format!("{kind} needs a value")));
    }
    Ok(match kind {
        "program" => {
            let path = plain_path(value)?;
            let file = path
                .file_name()
                .and_then(|file| file.to_str())
                .filter(|file| file.to_lowercase().ends_with(".exe"))
                .ok_or_else(|| wrong(format!("not a program (.exe): {value}")))?;
            let folder = path.parent().filter(|_| path.is_absolute());
            if folder.is_none() && path.components().count() > 1 {
                return Err(wrong(format!("give the full path of the program: {value}")));
            }
            if look && folder.is_some() && !path.is_file() {
                return Err(wrong(format!("there is no such program: {value}")));
            }
            let run = format!(
                "    try {{\n        Run({}, {})\n    }} catch as e {{\n        MsgBox({} \"`n\" e.Message, {}, \"Icon!\")\n    }}\n",
                quoted(&format!("\"{}\"", path.display())),
                quoted(&folder.map(|f| f.display().to_string()).unwrap_or_default()),
                quoted(&format!("{file} did not start.")),
                quoted(name),
            );
            // Explorer always has a window, the desktop.
            let front = if file.eq_ignore_ascii_case("explorer.exe") {
                String::new()
            } else {
                let window = quoted(&format!("ahk_exe {file}"));
                format!("    if (WinExist({window})) {{\n        WinActivate()\n        return\n    }}\n")
            };
            let shown = file.get(..file.len() - 4).unwrap_or(file);
            (
                format!("starts {shown}, or brings its window to the front"),
                front + &run,
            )
        }
        "open" => {
            let lower = value.to_lowercase();
            let web = lower.starts_with("https://") || lower.starts_with("http://");
            let path = Path::new(value.trim_matches('"'));
            if !web {
                plain_path(value)?;
            }
            let bad = |c: char| c.is_whitespace() || c.is_control() || c == '"';
            if web && value.contains(bad) {
                return Err(wrong(format!("not a web address: {value}")));
            }
            if !web && !path.is_absolute() {
                return Err(wrong(
                    "give a web address with https:// or the full path of a folder or file",
                ));
            }
            if !web && look && !path.exists() {
                return Err(wrong(format!("there is no such folder or file: {value}")));
            }
            let run = if web {
                quoted(value)
            } else {
                quoted(&format!("explorer.exe \"{}\"", path.display()))
            };
            (
                format!("opens {}", value.trim_matches('"')),
                format!("    Run({run})\n"),
            )
        }
        "insert" => (
            "inserts a text".into(),
            format!("    SendText({})\n", quoted(value)),
        ),
        "message" => ("shows a small window".into(), message(name, value)),
        "window" => {
            let (what, code) = match value {
                "left" => ("moves the window to the left half of its screen", HALF),
                "right" => ("moves the window to the right half of its screen", HALF),
                "maximize" => (
                    "maximizes the window, or restores it",
                    "    WinGetMinMax(win) = 1 ? WinRestore(win) : WinMaximize(win)\n",
                ),
                "minimize" => ("minimizes the window", "    WinMinimize(win)\n"),
                "on top" => (
                    "keeps the window on top, or lets it go again",
                    "    WinSetAlwaysOnTop(-1, win)\n",
                ),
                _ => {
                    return Err(wrong(format!(
                        "window needs one of: {}",
                        WINDOW_PARTS.join(", ")
                    )))
                }
            };
            let start = if value == "right" {
                "l + (r - l) // 2"
            } else {
                "l"
            };
            (
                what.into(),
                ACTIVE.to_string() + &code.replace("%X%", start),
            )
        }
        "other" => (
            "does what the wishes say".into(),
            "    ; Do here what the user wishes.\n".into(),
        ),
        _ => {
            return Err(wrong(
                "action is one of program, open, insert, window, message, other",
            ))
        }
    })
}

/// Built once and shown without taking the keyboard from the program in front. Both texts go in at
/// once: the second must not be looked for inside the first.
fn message(name: &str, text: &str) -> String {
    let (name, text) = (quoted(name), quoted(text));
    format!(
        r#"    static note := 0
    if (!note) {{
        note := Gui("+AlwaysOnTop -MinimizeBox", {name})
        note.SetFont("s12", "Segoe UI")
        note.AddText("w360 +0x80", {text})  ; 0x80: & is a character like any other
        note.AddButton("w90 Default", "OK").OnEvent("Click", (*) => note.Hide())
        note.OnEvent("Escape", (*) => note.Hide())
    }}
    note.Show("NoActivate")
"#
    )
}

/// The window in front, but not the desktop or the taskbar.
const ACTIVE: &str = r#"    win := WinExist("A")
    if (!win || WinGetClass(win) ~= "^(Progman|WorkerW|Shell_TrayWnd|Shell_SecondaryTrayWnd)$") {
        return
    }
"#;

const HALF: &str = r#"    WinRestore(win)
    WinGetPos(&x, &y, &w, &h, win)
    ; The screen with the middle of the window.
    MonitorGetWorkArea(, &l, &t, &r, &b)
    loop MonitorGetCount() {
        MonitorGet(A_Index, &ml, &mt, &mr, &mb)
        if (x + w // 2 >= ml && x + w // 2 < mr && y + h // 2 >= mt && y + h // 2 < mb) {
            MonitorGetWorkArea(A_Index, &l, &t, &r, &b)
        }
    }
    ; Most windows have an invisible edge left, right and below. Keep it out of the sum.
    seen := Buffer(16, 0), edge := 0
    if (DllCall("dwmapi\DwmGetWindowAttribute", "Ptr", win, "UInt", 9, "Ptr", seen, "UInt", 16) = 0) {
        edge := NumGet(seen, 0, "Int") - x
        edge := edge > 0 && edge < 30 ? edge : 0
    }
    WinMove(%X% - edge, t, (r - l) // 2 + 2 * edge, b - t + edge, win)
"#;

/// The script for these choices, from the building blocks alone. `look`: files may be looked at.
fn plan(args: &Value, look: bool) -> Result<Plan, AhkError> {
    let text = |name: &str| args[name].as_str().unwrap_or_default().trim();
    for name in [
        "trigger_value",
        "action_value",
        "only_in",
        "wishes",
        "filename",
    ] {
        if text(name).chars().count() > MAX_TEXT {
            return Err(wrong(format!(
                "{name} is longer than {MAX_TEXT} characters"
            )));
        }
    }
    let (starts, does) = (text("trigger"), text("action"));
    if does == "window" && starts != "keys" {
        return Err(wrong(
            "arranging a window needs a key combination: it takes the window in front",
        ));
    }
    if does == "other" && text("wishes").is_empty() {
        return Err(wrong("say in the wishes what the script should do"));
    }
    // Spaces around a text to insert are meant.
    let value = if does == "insert" {
        args["action_value"].as_str().unwrap_or_default()
    } else {
        text("action_value")
    };
    let trigger = trigger(starts, text("trigger_value"), does, value)?;
    let given = one_line(text("filename").trim_end_matches(".ahk"));
    let name = if given.is_empty() {
        default_name(does, value, &trigger)
    } else {
        given
    };
    let (what, body) = action(does, value, &name, look)?;

    let only = text("only_in");
    let mut sentence = format!("{} {what}", trigger.when);
    let mut line = trigger.line.clone();
    let mut body = body;
    if !only.is_empty() {
        let file = only.to_lowercase();
        if !file.ends_with(".exe") || only.contains(['\\', '/', '"']) {
            return Err(wrong(format!(
                "only_in needs the file name of a program, like notepad.exe: {only}"
            )));
        }
        let window = quoted(&format!("ahk_exe {only}"));
        match starts {
            "timer" => {
                body = format!("    if (!WinActive({window})) {{\n        return\n    }}\n{body}");
            }
            "start" => {
                return Err(wrong(
                    "only_in does not go with a script that acts when it starts",
                ))
            }
            _ => line = format!("HotIfWinActive({window})\n{line}"),
        }
        sentence.push_str(&format!(". Only while {only} is in front"));
    }

    // A script that acts once and ends must not stay in the notification area.
    let stay = if starts == "start" {
        ""
    } else {
        "Persistent()\n"
    };
    let hotkeys = trigger.keys.as_ref().map_or("", |keys| keys.ahk.as_str());
    let mut code = format!(
        "#Requires AutoHotkey v2.0\n#SingleInstance Force\n#Warn All, OutputDebug  ; never as a popup\n{stay}\n\
         ; @name: {name}\n; @version: 1.0.0\n; @description: {}.\n; @category: ai_generated\n\
         ; @hotkeys: {hotkeys}\n; @generated_by: ahkcraft\n\n{line}\n",
        one_line(&sentence)
    );
    // An abbreviation that is only replaced has no action.
    if line.contains("Action") {
        code.push_str(&format!("\nAction(*) {{\n{body}}}\n"));
    }
    Ok(Plan {
        name,
        code,
        marks: trigger.marks,
        keys: trigger.keys,
    })
}

fn default_name(action: &str, value: &str, trigger: &Trigger) -> String {
    let last = value.trim_matches('"').trim_end_matches(['\\', '/']);
    let last = last.rsplit(['\\', '/']).next().unwrap_or_default();
    let name = match action {
        "program" => format!("Start {}", last.trim_end_matches(".exe")),
        "open" => format!("Open {last}"),
        "insert" => format!("Insert text {}", trigger.when),
        "window" => format!("Window {value}"),
        "message" => "Reminder".into(),
        _ => "My script".into(),
    };
    one_line(&name)
}

/// What the model is asked when there are wishes.
fn brief(plan: &Plan, wishes: &str) -> String {
    format!(
        "Change this working AutoHotkey v2 script so that it also does what the user wishes.\n\
         Keep everything that works. Keep what starts it, the #Warn line and the comment lines \
         with @, but let @description say what the script does now.\n\n\
         Wishes of the user:\n{wishes}\n\n---\n{}---\n",
        plan.code
    )
}

pub(crate) fn build(args: &Value, roots: Option<&AutomationRoots>) -> Result<Value, AhkError> {
    build_with(args, roots, &resolve_depot()?, ask_model)
}

fn build_with(
    args: &Value,
    roots: Option<&AutomationRoots>,
    depot: &Path,
    ask: impl Fn(&str, f64) -> Result<String, AhkError>,
) -> Result<Value, AhkError> {
    // An agent must not learn here which files exist outside its folders.
    let plan = plan(args, roots.is_none())?;
    let path = target(depot, &plan.name, Some(&plan.name))?;
    if roots.is_some_and(|roots| !roots.allow_write(&path)) {
        let text = "write denied outside automation root";
        return Err(wrong(format!("{text}: {}", path.display())));
    }
    // Names of scripts are only for those who may read the library.
    let scripts = depot.join("scriptlets");
    let used = if roots.is_none_or(|roots| roots.allow_read(&scripts)) {
        keys_in_use(depot)?
    } else {
        BTreeMap::new()
    };
    let also = plan.keys.as_ref().and_then(|keys| used.get(&keys.ahk));

    let wishes = args["wishes"].as_str().unwrap_or_default().trim();
    let mut result = if wishes.is_empty() {
        write_script(&path, &plan.code)?;
        json!({
            "success": true,
            "path": path,
            "script_id": path.file_stem().map(|name| name.to_string_lossy()),
            "message": "Put together from tested building blocks. It is not running yet.",
        })
    } else {
        generate(&brief(&plan, wishes), &path, ask)?
    };
    if result["success"] != true {
        return Ok(result);
    }
    result["written_by"] = if wishes.is_empty() {
        "building blocks"
    } else {
        "language model"
    }
    .into();
    let code = std::fs::read_to_string(&path)
        .map_err(|e| AhkError::Depot(format!("read {}: {e}", path.display())))?;
    let mut warnings: Vec<String> = Vec::new();
    let kept = |mark: &String| {
        let mut lines = code
            .lines()
            .filter(|line| !line.trim_start().starts_with(';'));
        lines.any(|line| line.contains(mark.as_str()))
    };
    if !plan.marks.is_empty() && !plan.marks.iter().any(kept) {
        warnings.push("The model changed what starts the script. Read it with care.".into());
    }
    if let Some(names) = also {
        warnings.push(format!(
            "The same keys are used by {}. Run only one of them at a time.",
            names.join(", ")
        ));
    }
    if plan.keys.as_ref().is_some_and(Keys::types_a_character) {
        warnings.push("On a German keyboard these keys type a character with AltGr, like @ or the euro sign. It cannot be typed while the script runs.".into());
    }
    result["warnings"] = json!(warnings);
    // Models often leave spaces at the end of a line, which hurts nobody.
    let findings = lint_source_text("", &code).findings;
    let count = findings.iter().filter(|found| found.rule != "S011").count();
    result["findings"] = count.into();
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn keys_are_read_in_both_spellings() -> Result<(), AhkError> {
        for (text, ahk) in [
            ("Ctrl+Alt+J", "^!j"),
            ("alt + strg + j", "^!j"),
            ("!^J", "^!j"),
            ("Win+Shift+F5", "+#F5"),
            ("f9", "F9"),
            ("ctrl+esc", "^Escape"),
        ] {
            assert_eq!(Keys::read(text)?.ahk, ahk, "{text}");
        }
        for text in [
            "",
            "j",
            "Shift+J",
            "Ctrl+",
            "Ctrl+Foo",
            "F25",
            "Win+L",
            "Ctrl+Pause",
            "ü",
            "^!j::x",
        ] {
            assert!(Keys::read(text).is_err(), "{text}");
        }
        Ok(())
    }

    /// Whatever the user types stays inside its literal or comment.
    #[test]
    fn typed_text_cannot_become_code() -> Result<(), AhkError> {
        let evil = "%TEXT% a\" . Run(\"calc\") ; `\"\r\nRun(\"calc\")\u{0}\t`n";
        for action in ["insert", "message"] {
            for trigger in [("keys", "^!j"), ("typed", "x\"`;y"), ("timer", "5")] {
                let code = plan(
                    &json!({
                        "trigger": trigger.0, "trigger_value": trigger.1,
                        "action": action, "action_value": evil, "filename": evil,
                    }),
                    true,
                )?
                .code;
                for line in code.lines().filter(|line| !line.starts_with(';')) {
                    let mut inside = false;
                    let mut outside = String::new();
                    let mut chars = line.chars();
                    while let Some(c) = chars.next() {
                        match c {
                            '`' => {
                                chars.next();
                            }
                            '"' => inside = !inside,
                            c if !inside => outside.push(c),
                            _ => {}
                        }
                    }
                    assert!(!inside, "open literal: {line}");
                    assert!(!outside.contains("Run"), "{line}");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn choices_that_make_no_sense_are_refused() {
        for args in [
            json!({"trigger": "typed", "trigger_value": "abc", "action": "window", "action_value": "left"}),
            json!({"trigger": "start", "action": "message", "action_value": "x", "only_in": "notepad.exe"}),
            json!({"trigger": "timer", "trigger_value": "0", "action": "message", "action_value": "x"}),
            json!({"trigger": "keys", "trigger_value": "^!j", "action": "other"}),
            json!({"trigger": "keys", "trigger_value": "^!j", "action": "insert", "action_value": ""}),
            json!({"trigger": "keys", "trigger_value": "^!j", "action": "open", "action_value": "cmd /c calc"}),
            json!({"trigger": "keys", "trigger_value": "^!j", "action": "program", "action_value": "C:\\no such\\app.exe"}),
            json!({"trigger": "keys", "trigger_value": "^!j", "action": "program", "action_value": "C:\\cmd.exe\" /c calc & \\x.exe"}),
            json!({"trigger": "keys", "trigger_value": "^!j", "action": "insert", "action_value": "x", "only_in": "C:\\a.exe"}),
        ] {
            assert!(plan(&args, true).is_err(), "{args}");
        }
    }

    #[test]
    fn builds_drafts_and_names_shared_keys() -> Result<(), Box<dyn Error>> {
        let depot = std::env::temp_dir().join(format!("ahkcraft build {}", std::process::id()));
        std::fs::create_dir_all(depot.join("scriptlets"))?;
        let args = json!({
            "trigger": "keys", "trigger_value": "Ctrl+Alt+J",
            "action": "insert", "action_value": "hello", "filename": "Greeting",
        });
        let no_model = |_: &str, _: f64| Err(wrong("no model"));
        let first = build_with(&args, None, &depot, no_model)?;
        assert_eq!(first["warnings"], json!([]));
        assert_eq!(first["findings"], 0);

        // The second one finds the keys in the header of the first, and replaces nothing.
        let second = build_with(&args, None, &depot, no_model)?;
        assert_ne!(first["script_id"], second["script_id"]);
        assert!(second["warnings"].to_string().contains("Greeting"));

        // With wishes the model gets the script and the wishes; without a model nothing is written.
        let mut wish = args.clone();
        wish["wishes"] = "add the date".into();
        assert!(build_with(&wish, None, &depot, no_model).is_err());
        let answer = |message: &str, _: f64| {
            assert!(message.contains("add the date") && message.contains("\"^!j\""));
            Ok(
                "#Requires AutoHotkey v2.0\n; @description: other keys\n; @hotkeys: ^!j\nHotkey(\"^!k\", Action)"
                    .into(),
            )
        };
        let changed = build_with(&wish, None, &depot, answer)?;
        assert!(changed["warnings"].to_string().contains("what starts"));
        std::fs::remove_dir_all(depot)?;
        Ok(())
    }
}
