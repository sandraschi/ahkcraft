//! New scripts from a description, written by a language model that runs on this PC.
//!
//! The model talks the OpenAI-compatible protocol, as Ollama and LM Studio do. Its text is data:
//! it is checked and written to `scriptlets/ai_generated/`, never run.

use crate::catalog::scan_paths;
use crate::promote::{apply_persistence_fix, needs_persistence_fix};
use crate::AhkError;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

const SYSTEM: &str = include_str!("help/generator_prompt.md");
const DEFAULT_URL: &str = "http://127.0.0.1:11434/v1";
const DEFAULT_MODEL: &str = "gemma4:12b";
const MAX_ANSWER: usize = 8192;

/// Where a script for this request goes. A name that any script of the library has gets a number:
/// a draft replaces nothing, and its id means the draft.
pub(crate) fn target(
    depot: &Path,
    prompt: &str,
    filename: Option<&str>,
) -> Result<PathBuf, AhkError> {
    let folder = depot.join("scriptlets").join("ai_generated");
    let taken: HashSet<String> = scan_paths(depot)?
        .into_keys()
        .map(|id| id.to_lowercase())
        .collect();
    let stem = stem(filename, prompt);
    let mut name = stem.clone();
    let mut number = 1;
    loop {
        let path = folder.join(format!("{name}.ahk"));
        if !taken.contains(&name.to_lowercase()) && path.symlink_metadata().is_err() {
            return Ok(path);
        }
        number += 1;
        name = format!("{stem}_{number}");
    }
}

/// Letters, digits, `_` and `-` only, so a name never leads out of the folder.
fn stem(filename: Option<&str>, prompt: &str) -> String {
    let name = filename.map(|name| name.trim().trim_end_matches(".ahk"));
    let name: String = name
        .filter(|name| !name.is_empty())
        .unwrap_or(prompt)
        .chars()
        .take(80)
        .map(|c| match c {
            '-' => c,
            c if c.is_alphanumeric() => c,
            _ => '_',
        })
        .collect();
    match name.trim_matches('_') {
        "" => "generated".into(),
        name => name.into(),
    }
}

/// Ask for a script, once more if the answer is not usable, and write it to `path`.
/// `ask` gets the message and the temperature.
pub(crate) fn generate(
    prompt: &str,
    path: &Path,
    ask: impl Fn(&str, f64) -> Result<String, AhkError>,
) -> Result<Value, AhkError> {
    let mut code = extract(&ask(prompt, 0.3)?)?;
    let mut problem = check(&code)?;
    if let Some(text) = problem {
        let again = format!(
            "Fix this AutoHotkey v2 script.\nValidation error: {text}\n\n---\n{code}\n---\n\
             Output only the full corrected script with #Requires AutoHotkey v2.0 and metadata \
             lines ; @description: ... ; @category: ai_generated ..."
        );
        code = extract(&ask(&again, 0.2)?)?;
        problem = check(&code)?;
    }
    if let Some(text) = problem {
        return Ok(json!({
            "success": false,
            "error": format!("The model's answer is not a usable script: {text}. Nothing was written. Try a clearer description or a stronger model."),
            "preview": code.chars().take(1200).collect::<String>(),
        }));
    }
    let fixed = needs_persistence_fix(&code);
    if fixed {
        code = apply_persistence_fix(&code);
    }

    write_script(path, &code)?;
    Ok(json!({
        "success": true,
        "path": path,
        "script_id": path.file_stem().map(|name| name.to_string_lossy()),
        "persistence_auto_fixed": fixed,
        "message": "Read the script before you run it. A model wrote it, and it can do anything on this PC.",
    }))
}

/// Write a new script. A file that appeared in the meantime is not replaced.
pub(crate) fn write_script(path: &Path, code: &str) -> Result<(), AhkError> {
    let io =
        |what: &str, e: std::io::Error| AhkError::Depot(format!("{what} {}: {e}", path.display()));
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| io("create the folder of", e))?;
    }
    File::create_new(path)
        .and_then(|mut file| file.write_all(code.as_bytes()))
        .map_err(|e| io("write", e))
}

/// The script inside the model's answer.
fn extract(answer: &str) -> Result<String, AhkError> {
    // Some models put their reasoning first.
    let answer = answer.rsplit("</think>").next().unwrap_or(answer).trim();
    // A fence is often left open at the end.
    let fence = pattern(r"(?s)```[^\r\n`]*\r?\n(.*?)(?:```|\z)")?;
    let inner = fence.captures(answer).and_then(|found| found.get(1));
    Ok(inner
        .map_or(answer, |text| text.as_str().trim())
        .to_string())
}

/// What is wrong with a script, if anything.
fn check(code: &str) -> Result<Option<&'static str>, AhkError> {
    Ok(if code.chars().count() < 40 {
        Some("Generated output too short")
    } else if !code.contains("#Requires AutoHotkey v2") {
        Some("Missing #Requires AutoHotkey v2.0")
    } else if !pattern(r";\s*@description\s*:")?.is_match(code) {
        Some("Missing metadata line ; @description:")
    } else if code
        .lines()
        .any(|line| line.trim_start().starts_with("```"))
    {
        Some("Markdown fence inside the script")
    } else {
        None
    })
}

fn pattern(text: &str) -> Result<Regex, AhkError> {
    Regex::new(text).map_err(|e| AhkError::Input(e.to_string()))
}

/// `AHKCRAFT_LLM_<name>`, or the older `AUTOHOTKEY_LLM_<name>`.
fn setting(name: &str) -> Option<String> {
    ["AHKCRAFT", "AUTOHOTKEY"]
        .iter()
        .filter_map(|prefix| std::env::var(format!("{prefix}_LLM_{name}")).ok())
        .map(|value| value.trim().to_string())
        .find(|value| !value.is_empty())
}

/// Ask the language model on this PC.
pub(crate) fn ask_model(message: &str, temperature: f64) -> Result<String, AhkError> {
    let url = setting("BASE_URL").unwrap_or_else(|| DEFAULT_URL.into());
    let model = setting("MODEL").unwrap_or_else(|| DEFAULT_MODEL.into());
    let seconds = setting("TIMEOUT").unwrap_or_else(|| "120".into());
    let timeout = seconds
        .parse()
        .ok()
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
        .filter(|timeout| !timeout.is_zero())
        .ok_or_else(|| {
            AhkError::Input(format!(
                "the model timeout is not a number of seconds: {seconds}"
            ))
        })?;
    let key = setting("API_KEY");
    ask_at(&url, &model, key.as_deref(), timeout, message, temperature)
}

fn ask_at(
    url: &str,
    model: &str,
    key: Option<&str>,
    timeout: Duration,
    message: &str,
    temperature: f64,
) -> Result<String, AhkError> {
    let url = url.trim_end_matches('/');
    // Descriptions stay on this PC: no other host, also not by a redirect.
    if !pattern(r"^https?://(127\.0\.0\.1|localhost|\[::1\])(:\d+)?(/[^@\\]*)?$")?.is_match(url) {
        let text = "the address of the language model must be on this PC (127.0.0.1 or localhost)";
        return Err(AhkError::Input(format!("{text}: {url}")));
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout(timeout)
        .redirects(0)
        .build();
    let mut request = agent.post(&format!("{url}/chat/completions"));
    if let Some(key) = key {
        request = request.set("Authorization", &format!("Bearer {key}"));
    }
    let answer = request.send_json(json!({
        "model": model,
        "messages": [
            {"role": "system", "content": SYSTEM},
            {"role": "user", "content": message},
        ],
        "temperature": temperature,
        "max_tokens": MAX_ANSWER,
    }));
    let failed = |text: String| {
        AhkError::Input(format!(
            "no script from the language model {model} at {url}: {text}. Start Ollama or LM Studio, or set AHKCRAFT_LLM_BASE_URL and AHKCRAFT_LLM_MODEL. Nothing was written."
        ))
    };
    let reply: Value = match answer {
        Ok(response) => response.into_json().map_err(|e| failed(e.to_string()))?,
        Err(ureq::Error::Status(code, response)) => {
            let text = response.into_string().unwrap_or_default();
            let text: String = text.trim().chars().take(300).collect();
            return Err(failed(format!("status {code} {text}")));
        }
        Err(e) => return Err(failed(e.to_string())),
    };
    let choice = &reply["choices"][0];
    if choice["finish_reason"] == "length" {
        return Err(failed("the answer was cut off, it is too long".into()));
    }
    match choice["message"]["content"].as_str() {
        Some(text) if !text.trim().is_empty() => Ok(text.to_string()),
        _ => Err(failed("the answer was empty".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::error::Error;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// What the old Python generator did, `tests/fixtures/legacy/README.md`.
    fn recorded() -> Result<Value, serde_json::Error> {
        serde_json::from_str(include_str!("../tests/fixtures/legacy/generate.json"))
    }

    fn rows<'a>(all: &'a Value, name: &str) -> &'a [Value] {
        all[name].as_array().map_or(&[], Vec::as_slice)
    }

    #[test]
    fn reads_answers_like_the_old_generator() -> Result<(), Box<dyn Error>> {
        let all = recorded()?;
        for case in rows(&all, "extract") {
            let got = extract(case["input"].as_str().unwrap_or_default())?;
            match case["name"].as_str() {
                // The old one kept the fence in the script here, which AutoHotkey cannot run.
                Some("unknown_language_fence" | "unclosed_fence") => {
                    assert!(
                        got.starts_with("#Requires") && !got.contains("```"),
                        "{case}"
                    );
                }
                _ => assert_eq!(case["output"], got.as_str(), "{case}"),
            }
        }
        for case in rows(&all, "validate") {
            let problem = check(case["input"].as_str().unwrap_or_default())?;
            assert_eq!(case["ok"], problem.is_none(), "{case}");
        }
        for case in rows(&all, "file_stem") {
            let prompt = case["prompt"].as_str().unwrap_or_default();
            // The old one turned `a.b.ahk` into `a_b_ahk`.
            let expected = case["stem"].as_str().unwrap_or_default();
            let expected = expected.trim_end_matches("_ahk");
            assert_eq!(stem(case["filename"].as_str(), prompt), expected);
        }
        let thought = "<think>\n```\nno\n```\n</think>\n```ahk\nyes\n```";
        assert_eq!(extract(thought)?, "yes");
        assert_eq!(extract("``` AutoHotkey v2\nyes\n```\nIt says yes.")?, "yes");
        Ok(())
    }

    #[test]
    fn writes_only_usable_scripts() -> Result<(), Box<dyn Error>> {
        let all = recorded()?;
        let folder = std::env::temp_dir().join(format!("ahkcraft gen {}", std::process::id()));
        std::fs::create_dir_all(folder.join("scriptlets/games"))?;
        for case in rows(&all, "flows") {
            let prompt = case["prompt"].as_str().unwrap_or_default();
            if prompt.trim().len() < 3 {
                continue; // Refused before it gets here.
            }
            let path = target(&folder, prompt, case["filename"].as_str())?;
            let replies = RefCell::new(rows(case, "model_replies").iter());
            let result = generate(prompt, &path, |_, _| {
                let reply = replies.borrow_mut().next().and_then(Value::as_str);
                reply
                    .map(str::to_string)
                    .ok_or(AhkError::Input("no model".into()))
            });
            assert!(replies.borrow().len() == 0, "{case}");
            let good = result.is_ok_and(|value| value["success"] == true);
            assert_eq!(case["result"]["success"], good, "{case}");
            let expected = &case["files_written"];
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let written = std::fs::read_to_string(&path).ok();
            assert_eq!(expected[name].as_str(), written.as_deref(), "{case}");
        }

        // A draft replaces nothing, and no other script has its id.
        std::fs::write(folder.join("scriptlets/games/Snake.ahk"), "library")?;
        let first = target(&folder, "", Some("snake"))?;
        assert!(first.ends_with("ai_generated/snake_2.ahk"));
        std::fs::write(&first, "draft")?;
        assert!(target(&folder, "", Some("snake"))?.ends_with("snake_3.ahk"));
        let code = "#Requires AutoHotkey v2.0\n; @description: demo\nMsgBox(1)";
        assert!(generate("snake", &first, |_, _| Ok(code.into())).is_err());
        assert_eq!(std::fs::read_to_string(&first)?, "draft");
        std::fs::remove_dir_all(folder)?;
        Ok(())
    }

    /// A model that answers one request, with this status and body.
    fn model(status: &'static str, body: &'static str) -> std::io::Result<String> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let url = format!("http://{}/v1", listener.local_addr()?);
        std::thread::spawn(move || -> std::io::Result<()> {
            let (mut stream, _) = listener.accept()?;
            let mut request = Vec::new();
            let mut part = [0; 4096];
            while !request.ends_with(b"}") {
                let count = stream.read(&mut part)?;
                if count == 0 {
                    break;
                }
                request.extend_from_slice(&part[..count]);
            }
            let size = body.len();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n{body}"
            )
        });
        Ok(url)
    }

    #[test]
    fn a_model_that_fails_is_an_error() -> Result<(), Box<dyn Error>> {
        let ask = |url: &str| ask_at(url, "m", None, Duration::from_secs(10), "hello", 0.3);
        let good = r#"{"choices":[{"message":{"content":"text"},"finish_reason":"stop"}]}"#;
        assert_eq!(ask(&model("200 OK", good)?)?, "text");
        for (status, body) in [
            ("404 Not Found", r#"{"error":"no such model"}"#),
            ("302 Found\r\nLocation: http://127.0.0.1:9/", ""),
            ("200 OK", r#"{"choices":[]}"#),
            (
                "200 OK",
                r#"{"choices":[{"message":{"content":"half"},"finish_reason":"length"}]}"#,
            ),
        ] {
            assert!(ask(&model(status, body)?).is_err(), "{status} {body}");
        }
        for url in [
            "http://example.com/v1",
            "http://127.0.0.1.example.com/v1",
            "http://127.0.0.1@example.com/v1",
            "http://localhost:80@example.com/v1",
        ] {
            let refused = ask(url).err().map(|e| e.to_string());
            assert!(
                refused.is_some_and(|text| text.contains("on this PC")),
                "{url}"
            );
        }
        Ok(())
    }
}
