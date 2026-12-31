//! Help for people and agents who write scripts. The last two levels are the documents of this
//! repository, so they cannot disagree with them.

use crate::AhkError;
use serde_json::{json, Value};

const LEVELS: &[(&str, &str)] = &[
    ("quick", include_str!("help/quick.md")),
    ("reference", include_str!("help/reference.md")),
    ("language", include_str!("help/language.md")),
    ("usage", include_str!("help/usage.md")),
    ("tools", include_str!("../../../docs/TOOLS.md")),
    ("mcp_server", include_str!("../../../docs/ARCHITECTURE.md")),
];

/// One level, or only its sections that have `topic` in the heading.
pub(crate) fn help(level: &str, topic: &str) -> Result<Value, AhkError> {
    let names: Vec<&str> = LEVELS.iter().map(|(name, _)| *name).collect();
    let level = level.trim().to_lowercase();
    let Some((_, text)) = LEVELS.iter().find(|(name, _)| *name == level) else {
        let names = names.join(", ");
        return Err(AhkError::Input(format!(
            "unknown level {level:?}. Available: {names}"
        )));
    };
    let topic = topic.trim();
    let content = if topic.is_empty() {
        text.to_string()
    } else {
        let sections: Vec<&str> = text.split("\n## ").skip(1).collect();
        let heading = |section: &str| section.lines().next().unwrap_or_default().to_string();
        let found: Vec<String> = sections
            .iter()
            .filter(|section| {
                let heading = heading(section).to_lowercase();
                heading.contains(&topic.to_lowercase())
            })
            .map(|section| format!("## {}\n", section.trim_end()))
            .collect();
        if found.is_empty() {
            let all: Vec<String> = sections.iter().map(|section| heading(section)).collect();
            let all = all.join(", ");
            return Err(AhkError::Input(format!(
                "no section about {topic:?} in level {level}. Sections: {all}"
            )));
        }
        found.join("\n")
    };
    Ok(json!({ "level": level, "topic": topic, "content": content, "available_levels": names }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topic_picks_sections() -> Result<(), AhkError> {
        let all = help(" Reference ", "")?;
        let some = help("reference", "hotkey")?;
        let text = |value: &Value| value["content"].as_str().unwrap_or_default().to_string();
        assert!(text(&some).starts_with("## Hotkeys"));
        assert!(text(&some).len() < text(&all).len());
        assert!(text(&all).contains(text(&some).trim_end()));
        assert!(help("reference", "bananas").is_err());
        assert!(help("nope", "").is_err());
        Ok(())
    }
}
