//! AhkCraft window. Lists the library and drives the bridge, which is this program again,
//! started with `--bridge-serve`.
#![forbid(unsafe_code)]

use ahkcraft_core::{
    bridge_port, bridge_server, dispatch, dispatch_run, dispatch_stop, lint_editor_buffer,
    lint_scriptlets_tree, resolve_depot, scriptlet_path, status_report, AhkError, Command,
    DispatchResult, LintFinding, LintReport, ListSource, Report, ScriptletRow, SERVE_FLAG,
};
use eframe::egui;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == SERVE_FLAG) {
        let given = args.iter().skip_while(|arg| *arg != "--port").nth(1);
        let port = given.map_or_else(bridge_port, |text| {
            text.parse()
                .map_err(|_| AhkError::Input(format!("not a port: {text}")))
        });
        if let Err(e) = port.and_then(bridge_server::serve) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--smoke") {
        let report = status_report(ahkcraft_core::find_depot().as_deref());
        println!(
            "[ahkcraft] smoke ok scripts={} bridge={}",
            report.script_count, report.bridge_up
        );
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_title("AhkCraft"),
        ..Default::default()
    };
    eframe::run_native(
        "AhkCraft",
        options,
        Box::new(|_cc| Ok(Box::new(AhkApp::new()))),
    )
}

struct AhkApp {
    dark: bool,
    deutsch: bool,
    report: Report,
    page: Page,
    chat_in: String,
    chat_log: String,
    scriptlets: Vec<ScriptletRow>,
    list_source: Option<ListSource>,
    selected: Option<String>,
    filter: String,
    action_log: String,
    list_error: String,
    editor_label: String,
    editor_body: String,
    editor_loaded_id: Option<String>,
    lint_error: String,
    lint_report: Option<LintReport>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Library,
    Chat,
    Help,
}

impl AhkApp {
    fn new() -> Self {
        let depot = ahkcraft_core::find_depot();
        let mut app = Self {
            dark: true,
            deutsch: false,
            report: status_report(depot.as_deref()),
            page: Page::Library,
            chat_in: String::new(),
            chat_log: String::new(),
            scriptlets: Vec::new(),
            list_source: None,
            selected: None,
            filter: String::new(),
            action_log: String::new(),
            list_error: String::new(),
            editor_label: String::new(),
            editor_body: String::new(),
            editor_loaded_id: None,
            lint_error: String::new(),
            lint_report: None,
        };
        app.reload_catalog();
        app
    }

    fn reload_catalog(&mut self) {
        self.report = status_report(ahkcraft_core::find_depot().as_deref());
        self.list_error.clear();
        match dispatch(Command::List) {
            Ok(DispatchResult::List { scriptlets, source }) => {
                self.scriptlets = scriptlets;
                self.list_source = Some(source);
            }
            Ok(_) => {
                self.list_error = self.word("Unexpected response.", "Unerwartete Antwort.");
            }
            Err(e) => self.list_error = e.to_string(),
        }
    }

    fn sync_editor_from_selection(&mut self) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        if self.editor_loaded_id.as_deref() == Some(id.as_str()) {
            return;
        }
        let depot = match resolve_depot() {
            Ok(path) => path,
            Err(e) => {
                self.lint_error = e.to_string();
                return;
            }
        };
        let path = scriptlet_path(&depot, &id);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                self.editor_body = text;
                self.editor_label = format!("{id} ({})", path.display());
                self.editor_loaded_id = Some(id);
                self.lint_error.clear();
                self.lint_report = None;
            }
            Err(e) => {
                self.lint_error = format!("{}: {e}", path.display());
            }
        }
    }

    fn lint_buffer(&mut self) {
        self.lint_error.clear();
        let label = if self.editor_label.is_empty() {
            self.word("Editor buffer", "Editor-Puffer").to_string()
        } else {
            self.editor_label.clone()
        };
        match lint_editor_buffer(&label, &self.editor_body) {
            Ok(report) => self.lint_report = Some(report),
            Err(AhkError::Lint(m)) => {
                self.lint_report = None;
                self.lint_error = m;
            }
            Err(e) => {
                self.lint_report = None;
                self.lint_error = e.to_string();
            }
        }
    }

    fn lint_whole_depot(&mut self) {
        self.lint_error.clear();
        let depot = match resolve_depot() {
            Ok(path) => path,
            Err(e) => {
                self.lint_error = e.to_string();
                return;
            }
        };
        match lint_scriptlets_tree(&depot) {
            Ok(report) => self.lint_report = Some(report),
            Err(AhkError::Lint(m)) => {
                self.lint_report = None;
                self.lint_error = m;
            }
            Err(e) => {
                self.lint_report = None;
                self.lint_error = e.to_string();
            }
        }
    }

    fn severity_color(finding: &LintFinding) -> egui::Color32 {
        match finding.severity.as_str() {
            "error" => egui::Color32::from_rgb(255, 120, 120),
            "warning" => egui::Color32::from_rgb(255, 200, 80),
            _ => egui::Color32::from_rgb(140, 200, 255),
        }
    }

    fn run_selected(&mut self) {
        let Some(id) = self.selected.clone() else {
            self.action_log = self.word("Select a script first.", "Zuerst ein Skript waehlen.");
            return;
        };
        match dispatch_run(&id) {
            Ok(DispatchResult::Action { ok, message }) => {
                self.action_log = message;
                if ok {
                    self.reload_catalog();
                }
            }
            Err(e) => self.action_log = e.to_string(),
            Ok(_) => {}
        }
    }

    fn stop_selected(&mut self) {
        let Some(id) = self.selected.clone() else {
            self.action_log = self.word("Select a script first.", "Zuerst ein Skript waehlen.");
            return;
        };
        match dispatch_stop(&id) {
            Ok(DispatchResult::Action { message, .. }) => {
                self.action_log = message;
                self.reload_catalog();
            }
            Err(e) => self.action_log = e.to_string(),
            Ok(_) => {}
        }
    }

    fn word(&self, en: &str, de: &str) -> String {
        if self.deutsch {
            de.to_string()
        } else {
            en.to_string()
        }
    }

    fn selected_row(&self) -> Option<&ScriptletRow> {
        let id = self.selected.as_deref()?;
        self.scriptlets.iter().find(|r| r.id == id)
    }
}

impl eframe::App for AhkApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let text = if self.dark {
            egui::Color32::from_rgb(232, 236, 244)
        } else {
            egui::Color32::from_rgb(26, 30, 46)
        };
        let visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        ui.ctx().set_visuals(visuals);
        ui.style_mut().visuals.override_text_color = Some(text);

        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button(self.word("Refresh", "Neu laden")).clicked() {
                        self.reload_catalog();
                        ui.close();
                    }
                    if ui.button(self.word("Quit", "Beenden")).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button("Edit", |ui| {
                    ui.label(self.word(
                        "The .ahk file stays the source.",
                        "Die .ahk Datei bleibt die Quelle.",
                    ));
                });
                ui.menu_button("View", |ui| {
                    if ui.button("Dark").clicked() {
                        self.dark = true;
                    }
                    if ui.button("Light").clicked() {
                        self.dark = false;
                    }
                    if ui.button("English").clicked() {
                        self.deutsch = false;
                    }
                    if ui.button("Deutsch").clicked() {
                        self.deutsch = true;
                    }
                });
                ui.menu_button("Insert", |ui| {
                    ui.label(self.word(
                        "New scripts still land in scriptlets/ai_generated.",
                        "Neue Skripte landen weiter in scriptlets/ai_generated.",
                    ));
                });
                ui.menu_button("Modify", |ui| {
                    if ui
                        .button(self.word("Lint editor buffer", "Editor linten"))
                        .clicked()
                    {
                        self.lint_buffer();
                        ui.close();
                    }
                    if ui
                        .button(self.word("Lint all scriptlets", "Alle Skripte linten"))
                        .clicked()
                    {
                        self.lint_whole_depot();
                        ui.close();
                    }
                });
                ui.menu_button("Commands", |ui| {
                    if ui
                        .button(self.word("Run selected", "Auswahl starten"))
                        .clicked()
                    {
                        self.run_selected();
                        ui.close();
                    }
                    if ui
                        .button(self.word("Stop selected", "Auswahl stoppen"))
                        .clicked()
                    {
                        self.stop_selected();
                        ui.close();
                    }
                });
                ui.menu_button("Window", |ui| {
                    if ui.button(self.word("Library", "Bibliothek")).clicked() {
                        self.page = Page::Library;
                    }
                    if ui.button("Chat").clicked() {
                        self.page = Page::Chat;
                    }
                });
                ui.menu_button("Help", |ui| {
                    if ui.button("Command Palette").clicked() {
                        self.page = Page::Help;
                    }
                    if ui.button("Keyboard Shortcuts").clicked() {
                        self.page = Page::Help;
                    }
                    if ui.button("Licenses").clicked() {
                        self.page = Page::Help;
                    }
                    if ui.button("About").clicked() {
                        self.page = Page::Help;
                    }
                });
            });
        });

        egui::Panel::left("sidebar").show(ui, |ui| {
            ui.heading("AhkCraft");
            ui.label(self.word("Library", "Bibliothek"));
            ui.label(format!(
                "{} {}",
                self.report.script_count,
                self.word("scripts", "Skripte")
            ));
            let bridge = if self.report.bridge_up {
                self.word("Bridge up", "Bruecke da")
            } else {
                self.word("Bridge down", "Bruecke aus")
            };
            ui.label(bridge);
            if let Some(src) = self.list_source {
                let label = match src {
                    ListSource::Bridge => self.word("live bridge", "live Bruecke"),
                    ListSource::Depot => self.word("depot scan", "Depot-Scan"),
                };
                ui.label(label);
            }
            if ui.button(self.word("Library", "Bibliothek")).clicked() {
                self.page = Page::Library;
            }
            if ui.button("Chat").clicked() {
                self.page = Page::Chat;
            }
        });

        egui::CentralPanel::default().show(ui, |ui| match self.page {
            Page::Library => {
                self.sync_editor_from_selection();
                ui.heading(self.word("Script library", "Skriptbibliothek"));
                ui.label(&self.report.depot);
                ui.horizontal(|ui| {
                    ui.label(self.word("Filter", "Filter"));
                    ui.text_edit_singleline(&mut self.filter);
                    if ui.button(self.word("Refresh", "Neu laden")).clicked() {
                        self.reload_catalog();
                    }
                    if ui.button(self.word("Run", "Start")).clicked() {
                        self.run_selected();
                    }
                    if ui.button(self.word("Stop", "Stopp")).clicked() {
                        self.stop_selected();
                    }
                    if ui.button(self.word("Lint buffer", "Lint Puffer")).clicked() {
                        self.lint_buffer();
                    }
                    if ui.button(self.word("Lint tree", "Lint Baum")).clicked() {
                        self.lint_whole_depot();
                    }
                });
                if !self.list_error.is_empty() {
                    ui.colored_label(egui::Color32::LIGHT_RED, &self.list_error);
                }
                if !self.action_log.is_empty() {
                    ui.label(&self.action_log);
                }
                ui.columns(2, |columns| {
                    columns[0].vertical(|ui| {
                        let visible: Vec<ScriptletRow> = self
                            .scriptlets
                            .iter()
                            .filter(|row| {
                                let needle = self.filter.to_ascii_lowercase();
                                if needle.is_empty() {
                                    return true;
                                }
                                row.id.to_ascii_lowercase().contains(&needle)
                                    || row.name.to_ascii_lowercase().contains(&needle)
                                    || row.category.to_ascii_lowercase().contains(&needle)
                            })
                            .cloned()
                            .collect();
                        egui::ScrollArea::vertical()
                            .max_height(420.0)
                            .show(ui, |ui| {
                                for row in &visible {
                                    let running = if row.running { " *" } else { "" };
                                    let label = format!(
                                        "{}{}  [{}] {}",
                                        row.id, running, row.category, row.name
                                    );
                                    let selected =
                                        self.selected.as_deref() == Some(row.id.as_str());
                                    if ui.selectable_label(selected, label).clicked() {
                                        self.selected = Some(row.id.clone());
                                        self.editor_loaded_id = None;
                                    }
                                }
                            });
                        if let Some(row) = self.selected_row() {
                            ui.separator();
                            if !row.hotkeys.is_empty() {
                                ui.label(format!(
                                    "{}: {}",
                                    self.word("Hotkeys", "Hotkeys"),
                                    row.hotkeys
                                ));
                            }
                        }
                    });
                    columns[1].vertical(|ui| {
                        ui.label(self.word("Editor", "Editor"));
                        if self.editor_label.is_empty() {
                            ui.label(self.word(
                                "Select a scriptlet to edit.",
                                "Skript waehlen zum Bearbeiten.",
                            ));
                        } else {
                            ui.label(&self.editor_label);
                        }
                        egui::ScrollArea::vertical()
                            .max_height(220.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.editor_body)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_width(f32::INFINITY),
                                );
                            });
                        if !self.lint_error.is_empty() {
                            ui.colored_label(egui::Color32::LIGHT_RED, &self.lint_error);
                        }
                        if let Some(report) = &self.lint_report {
                            ui.label(format!(
                                "{}: {} {}, {} {}",
                                report.label,
                                self.word("findings", "Befunde"),
                                report.findings.len(),
                                self.word("files", "Dateien"),
                                report.files_with_issues,
                            ));
                            egui::ScrollArea::vertical()
                                .max_height(180.0)
                                .show(ui, |ui| {
                                    for finding in &report.findings {
                                        let line = format!(
                                            "L{} {} {} {}",
                                            finding.line,
                                            finding.rule,
                                            finding.severity,
                                            finding.message
                                        );
                                        ui.colored_label(Self::severity_color(finding), line);
                                    }
                                });
                        }
                    });
                });
            }
            Page::Chat => {
                ui.heading("Chat");
                ui.label(&self.chat_log);
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.chat_in);
                    if ui.button(self.word("Send", "Senden")).clicked() {
                        self.chat_log = "no model selected".to_string();
                        self.chat_in.clear();
                    }
                });
            }
            Page::Help => {
                ui.heading("About");
                ui.label("AhkCraft 0.1.0");
                ui.label(self.word(
                    "AutoHotkey work started in spring 2025. The scripts stay .ahk.",
                    "Die AutoHotkey-Arbeit begann im Fruehjahr 2025. Die Skripte bleiben .ahk.",
                ));
            }
        });
    }
}
