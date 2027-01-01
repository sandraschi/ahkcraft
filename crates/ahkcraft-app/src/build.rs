//! The page that builds a script from choices. The work is done by the tool `ahk_build`, beside the
//! window: a language model can take two minutes.

use crate::{tr, trf};
use ahkcraft_core::{call_tool, known_programs, Keys, WINDOW_PARTS};
use craft_biz_ui::egui::{self, Ui};
use craft_biz_ui::{widgets, Tone};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// Name for the tool, name for people.
type Choice = (&'static str, &'static str);

const STARTS: &[Choice] = &[
    ("keys", "Key combination"),
    ("typed", "Typed abbreviation"),
    ("timer", "Timer"),
    ("start", "Starting the script"),
];

const DOES: &[Choice] = &[
    ("program", "Start a program"),
    ("open", "Open a folder, file or website"),
    ("insert", "Insert text"),
    ("window", "Arrange the window"),
    ("message", "Show a small window"),
    ("other", "Something else"),
];

const PARTS: &[&str] = &[
    "Left half",
    "Right half",
    "Maximize or restore",
    "Minimize",
    "Keep on top, or not",
];

pub struct Build {
    starts: usize,
    keys: String,
    typed: String,
    minutes: u32,
    does: usize,
    program: String,
    place: String,
    text: String,
    part: usize,
    only_in: String,
    wishes: String,
    name: String,
    programs: Option<Vec<(String, String)>>,
    working: Option<Receiver<Value>>,
    problem: String,
}

impl Default for Build {
    fn default() -> Self {
        Self {
            starts: 0,
            keys: String::new(),
            typed: String::new(),
            minutes: 30,
            does: 0,
            program: String::new(),
            place: String::new(),
            text: String::new(),
            part: 0,
            only_in: String::new(),
            wishes: String::new(),
            name: String::new(),
            programs: None,
            working: None,
            problem: String::new(),
        }
    }
}

/// A pill that a screen reader reads, and says when it changes.
fn state(ui: &mut Ui, text: &str, tone: Tone) {
    let pill = widgets::pill(ui, text, tone);
    pill.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    announce(ui, pill.id);
}

fn announce(ui: &Ui, id: egui::Id) {
    ui.ctx()
        .accesskit_node_builder(id, |node| node.set_live(egui::accesskit::Live::Polite));
}

fn id(choices: &[Choice], at: usize) -> &'static str {
    choices.get(at).map_or("", |choice| choice.0)
}

/// A drop-down list. Gives the entry that was clicked.
fn pick<'a>(
    ui: &mut Ui,
    salt: &str,
    label: &str,
    shown: &str,
    entries: impl Iterator<Item = &'a str>,
) -> Option<usize> {
    let mut clicked = None;
    let combo = egui::ComboBox::from_id_salt(salt)
        .selected_text(shown)
        .width(240.0)
        .show_ui(ui, |ui| {
            for (at, entry) in entries.enumerate() {
                if ui.selectable_label(entry == shown, entry).clicked() {
                    clicked = Some(at);
                }
            }
        });
    combo.response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("{label}: {shown}"))
    });
    clicked
}

fn line(ui: &mut Ui, label: &str, text: &mut String, hint: &str) {
    let field = egui::TextEdit::singleline(text)
        .hint_text(hint)
        .desired_width(360.0);
    ui.add(field)
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
}

fn lines(ui: &mut Ui, label: &str, text: &mut String, hint: &str) {
    let field = egui::TextEdit::multiline(text)
        .hint_text(hint)
        .desired_rows(3)
        .desired_width(520.0);
    ui.add(field)
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
}

impl Build {
    fn args(&self) -> Value {
        let starts = id(STARTS, self.starts);
        let does = id(DOES, self.does);
        let trigger_value = match starts {
            "keys" => self.keys.clone(),
            "typed" => self.typed.clone(),
            "timer" => self.minutes.to_string(),
            _ => String::new(),
        };
        let action_value = match does {
            "program" => &self.program,
            "open" => &self.place,
            "insert" | "message" => &self.text,
            "window" => WINDOW_PARTS.get(self.part).copied().unwrap_or_default(),
            _ => "",
        };
        // What the page does not show must not count.
        let only_in = if starts == "start" { "" } else { &self.only_in };
        json!({
            "trigger": starts, "trigger_value": trigger_value,
            "action": does, "action_value": action_value,
            "only_in": only_in, "wishes": self.wishes, "filename": self.name,
        })
    }

    /// Draws the page. Gives the answer of the tool once a script is there.
    pub fn page(&mut self, ui: &mut Ui, used: &BTreeMap<String, Vec<String>>) -> Option<Value> {
        let about = tr("Choose what starts the script and what it does. The new script opens in the editor. It does not run by itself.");
        widgets::page_header(ui, tr("Build a script"), about, |_| {});
        egui::ScrollArea::vertical().show(ui, |ui| {
            widgets::card(ui, |ui| {
                ui.set_width(ui.available_width());
                self.starts_part(ui, used);
                self.does_part(ui);
                if id(STARTS, self.starts) != "start" {
                    self.only_part(ui);
                }
            });
            widgets::card(ui, |ui| {
                ui.set_width(ui.available_width());
                let label = tr("Extra wishes");
                widgets::field(ui, label, |ui| {
                    lines(ui, label, &mut self.wishes, tr("Optional, in your own words"));
                });
                ui.label(tr("With wishes, the language model on this PC writes the script. Without, it is put together from tested parts."));
                let label = tr("Name");
                widgets::field(ui, label, |ui| {
                    line(ui, label, &mut self.name, tr("Optional"));
                });
            });
            self.button(ui)
        })
        .inner
    }

    fn starts_part(&mut self, ui: &mut Ui, used: &BTreeMap<String, Vec<String>>) {
        let label = tr("Starts with");
        widgets::field(ui, label, |ui| {
            let shown = STARTS.get(self.starts).map_or("", |choice| tr(choice.1));
            let entries = STARTS.iter().map(|choice| tr(choice.1));
            self.starts = pick(ui, "starts", label, shown, entries).unwrap_or(self.starts);
        });
        match id(STARTS, self.starts) {
            "keys" => widgets::field(ui, tr("Keys"), |ui| {
                line(ui, tr("Keys"), &mut self.keys, tr("for example Ctrl+Alt+J"));
                if self.keys.trim().is_empty() {
                    return;
                }
                match Keys::read(&self.keys) {
                    Ok(keys) if keys.types_a_character() => {
                        state(
                            ui,
                            tr("types a character with AltGr on a German keyboard"),
                            Tone::Warn,
                        );
                    }
                    Ok(keys) => match used.get(&keys.ahk) {
                        Some(names) => {
                            let names = names.join(", ");
                            let text = trf("used by {names}", &[("names", &names)]);
                            state(ui, &text, Tone::Warn);
                        }
                        None => {
                            state(ui, tr("free in the library"), Tone::Ok);
                        }
                    },
                    Err(_) => {
                        state(ui, tr("not complete"), Tone::Info);
                    }
                }
            }),
            "typed" => widgets::field(ui, tr("Abbreviation"), |ui| {
                line(
                    ui,
                    tr("Abbreviation"),
                    &mut self.typed,
                    tr("for example mfg"),
                );
                ui.label(tr("then a space or Enter"));
            }),
            "timer" => widgets::field(ui, tr("Every"), |ui| {
                let minutes = ui.add(egui::DragValue::new(&mut self.minutes).range(1..=1440));
                let label = ui.label(tr("minutes"));
                minutes.labelled_by(label.id);
            }),
            _ => {}
        }
    }

    fn does_part(&mut self, ui: &mut Ui) {
        let label = tr("Does");
        widgets::field(ui, label, |ui| {
            let shown = DOES.get(self.does).map_or("", |choice| tr(choice.1));
            let entries = DOES.iter().map(|choice| tr(choice.1));
            self.does = pick(ui, "does", label, shown, entries).unwrap_or(self.does);
        });
        match id(DOES, self.does) {
            "program" => widgets::field(ui, tr("Program"), |ui| {
                let programs = self.programs.get_or_insert_with(known_programs);
                let names = programs.iter().map(|program| program.0.as_str());
                let known = programs.iter().find(|program| program.1 == self.program);
                let shown = known.map_or(tr("Pick one, or type the path"), |program| &program.0);
                let clicked = pick(ui, "program", tr("Program"), shown, names);
                if let Some(program) = clicked.and_then(|at| programs.get(at)) {
                    self.program = program.1.clone();
                }
                line(ui, tr("Program"), &mut self.program, "C:\\...\\app.exe");
            }),
            "open" => widgets::field(ui, tr("Opens"), |ui| {
                line(
                    ui,
                    tr("Opens"),
                    &mut self.place,
                    tr("https://... or the full path"),
                );
            }),
            "insert" | "message" => widgets::field(ui, tr("Text"), |ui| {
                lines(ui, tr("Text"), &mut self.text, "");
            }),
            "window" => widgets::field(ui, tr("Window"), |ui| {
                let shown = PARTS.get(self.part).map_or("", |part| tr(part));
                let entries = PARTS.iter().map(|part| tr(part));
                let clicked = pick(ui, "part", tr("Window"), shown, entries);
                self.part = clicked.unwrap_or(self.part);
            }),
            _ => {
                ui.label(tr("Say in the extra wishes what the script should do."));
            }
        }
    }

    fn only_part(&mut self, ui: &mut Ui) {
        let label = tr("Only in");
        widgets::field(ui, label, |ui| {
            let programs = self.programs.get_or_insert_with(known_programs);
            let file = |path: &str| path.rsplit('\\').next().unwrap_or_default().to_string();
            let any = tr("Any program");
            let known = programs.iter().find(|p| file(&p.1) == self.only_in);
            let shown = match known {
                _ if self.only_in.is_empty() => any,
                Some(program) => &program.0,
                None => &self.only_in,
            };
            let names = programs.iter().map(|program| program.0.as_str());
            let entries = std::iter::once(any).chain(names);
            if let Some(at) = pick(ui, "only", label, shown, entries) {
                let program = at.checked_sub(1).and_then(|at| programs.get(at));
                self.only_in = program.map_or_else(String::new, |program| file(&program.1));
            }
            line(
                ui,
                label,
                &mut self.only_in,
                tr("or type it, for example chrome.exe"),
            );
        });
    }

    fn button(&mut self, ui: &mut Ui) -> Option<Value> {
        let answer = match self.working.as_ref().map(Receiver::try_recv) {
            Some(Ok(answer)) => Some(answer),
            Some(Err(TryRecvError::Disconnected)) => {
                Some(json!({"success": false, "error": tr("Building the script failed.")}))
            }
            Some(Err(TryRecvError::Empty)) | None => None,
        };
        let mut built = None;
        if let Some(answer) = answer {
            self.working = None;
            if answer["success"] == true {
                built = Some(answer);
            } else {
                self.problem = answer["error"].as_str().unwrap_or_default().to_string();
            }
        }
        ui.horizontal(|ui| {
            if self.working.is_some() {
                ui.spinner();
                let busy = ui.label(tr("Building. The language model can take two minutes."));
                announce(ui, busy.id);
            } else if widgets::primary(ui, tr("Build")).clicked() {
                self.problem.clear();
                let (send, receive) = channel();
                self.working = Some(receive);
                let (args, ctx) = (self.args(), ui.ctx().clone());
                std::thread::spawn(move || {
                    // Nobody listens any more if the window was closed.
                    send.send(call_tool("ahk_build", &args, None)).ok();
                    ctx.request_repaint();
                });
            }
        });
        if !self.problem.is_empty() {
            state(ui, tr("not built"), Tone::Danger);
            let problem = ui.label(&self.problem);
            announce(ui, problem.id);
        }
        built
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahkcraft_core::tools_schema;

    /// The form offers exactly what the tool takes.
    #[test]
    fn choices_match_the_tool() {
        let tools = tools_schema();
        let tool = tools
            .as_array()
            .and_then(|all| all.iter().find(|tool| tool["name"] == "ahk_build"));
        let fields = tool.map(|tool| &tool["inputSchema"]["properties"]);
        for (field, choices) in [("trigger", STARTS), ("action", DOES)] {
            let ids: Vec<&str> = choices.iter().map(|choice| choice.0).collect();
            assert_eq!(fields.map(|f| &f[field]["enum"]), Some(&json!(ids)));
        }
        assert_eq!(PARTS.len(), WINDOW_PARTS.len());
    }
}
