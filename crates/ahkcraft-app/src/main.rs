//! AhkCraft window. It lists the depot and asks the bridge. It does not bind 10764.
#![forbid(unsafe_code)]

use ahkcraft_core::{dispatch, Command, Report};
use eframe::egui;

fn main() -> eframe::Result {
    let mut args = std::env::args().skip(1);
    if args.any(|arg| arg == "--smoke") {
        let report = dispatch(Command::Status);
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
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Library,
    Chat,
    Help,
}

impl AhkApp {
    fn new() -> Self {
        Self {
            dark: true,
            deutsch: false,
            report: dispatch(Command::Status),
            page: Page::Library,
            chat_in: String::new(),
            chat_log: String::new(),
        }
    }

    fn refresh(&mut self) {
        self.report = dispatch(Command::Status);
    }

    fn word(&self, en: &str, de: &str) -> String {
        if self.deutsch {
            de.to_string()
        } else {
            en.to_string()
        }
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
                        self.refresh();
                        ui.close();
                    }
                    if ui.button(self.word("Quit", "Beenden")).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button("Edit", |ui| {
                    ui.label(self.word("The .ahk file stays the source.", "Die .ahk Datei bleibt die Quelle."));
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
                    ui.label(self.word(
                        "Lint stays ahk-lint. Not wired in this scaffold.",
                        "Lint bleibt ahk-lint. In diesem Geruest noch nicht verbunden.",
                    ));
                });
                ui.menu_button("Commands", |ui| {
                    if ui.button(self.word("Bridge status", "Bruecke")).clicked() {
                        self.refresh();
                        self.page = Page::Library;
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
            ui.label(format!("{} {}", self.report.script_count, self.word("scripts", "Skripte")));
            let bridge = if self.report.bridge_up {
                self.word("Bridge up", "Bruecke da")
            } else {
                self.word("Bridge down", "Bruecke aus")
            };
            ui.label(bridge);
            if ui.button(self.word("Library", "Bibliothek")).clicked() {
                self.page = Page::Library;
            }
            if ui.button("Chat").clicked() {
                self.page = Page::Chat;
            }
        });

        egui::CentralPanel::default().show(ui, |ui| match self.page {
            Page::Library => {
                ui.heading(self.word("Script library", "Skriptbibliothek"));
                ui.label(&self.report.depot);
                ui.label(self.word(
                    "Run and stop stay on the AutoHotkey bridge. Closing this window leaves it running.",
                    "Start und Stopp bleiben an der AutoHotkey-Bruecke. Dieses Fenster zu schliessen laesst sie laufen.",
                ));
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
