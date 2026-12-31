//! The welcome screen: one line of identity, three starter cards, three readiness pills and a
//! remembered "show on startup". The pills say what the last status call found.

use crate::tr;
use craft_biz_ui::egui::{self, vec2, Pos2, RichText, Stroke, Ui};
use craft_biz_ui::{theme, widgets, Tone};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Library,
    Dashboard,
    Check,
    Help,
    Enter,
}

pub struct Welcome {
    pub open: bool,
    show_on_startup: bool,
    /// Exists when the user does not want the screen on startup.
    flag: PathBuf,
}

impl Welcome {
    /// `open` decides for this start; `None` goes by the remembered choice.
    pub fn new(folder: PathBuf, open: Option<bool>) -> Self {
        let flag = folder.join("welcome_hide.flag");
        let show_on_startup = !flag.exists();
        Self {
            open: open.unwrap_or(show_on_startup),
            show_on_startup,
            flag,
        }
    }

    fn remember(&self) -> std::io::Result<()> {
        if self.show_on_startup {
            return std::fs::remove_file(&self.flag);
        }
        if let Some(folder) = self.flag.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(&self.flag, "")
    }

    /// Draw the screen if it is open. Any choice closes it. `Err` means that the startup choice
    /// could not be saved.
    pub fn show(&mut self, ctx: &egui::Context, status: &Value) -> Result<Option<Action>, String> {
        if !self.open {
            return Ok(None);
        }
        let mut action = None;
        let mut saved = Ok(());
        // A modal dims the window behind it, keeps the keyboard inside and closes with Escape.
        let modal = egui::Modal::new(egui::Id::unique("ahkcraft.welcome")).show(ctx, |ui| {
            let room = ctx.content_rect().size() - vec2(60.0, 60.0);
            ui.set_width(room.x.min(780.0));
            egui::ScrollArea::vertical()
                .max_height(room.y)
                .min_scrolled_height(room.y)
                .show(ui, |ui| {
                    identity(ui);
                    ui.add_space(14.0);
                    action = cards(ui);
                    ui.add_space(14.0);
                    pills(ui, status);
                    ui.add_space(10.0);
                    ui.separator();
                    let text = tr("Show this welcome screen on startup");
                    if ui.checkbox(&mut self.show_on_startup, text).changed() {
                        saved = self.remember();
                    }

                    ui.horizontal(|ui| {
                        if widgets::primary(ui, tr("Enter AhkCraft")).clicked() {
                            action = Some(Action::Enter);
                        }
                        if ui.button(tr("Help")).clicked() {
                            action = Some(Action::Help);
                        }
                    });
                });
        });
        if action.is_none() && modal.should_close() {
            action = Some(Action::Enter);
        }
        self.open = action.is_none();
        saved.map_err(|e| format!("{}: {e}", self.flag.display()))?;
        Ok(action)
    }
}

fn identity(ui: &mut Ui) {
    ui.horizontal(|ui| {
        emblem(ui);
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.heading(format!("AhkCraft {}", env!("CARGO_PKG_VERSION")));
            ui.label(tr(
                "Find, check, edit and run your AutoHotkey v2 scripts on this PC.",
            ));
        });
    });
}

fn cards(ui: &mut Ui) -> Option<Action> {
    let cards = [
        (
            "Run a script",
            "Pick one from the library, read what it does, and start it. Needs AutoHotkey v2.",
            "Open the library",
            Action::Library,
        ),
        (
            "Use the dashboard",
            "Every script as a card with Run and Stop, in your browser. Starts the local bridge if it is down.",
            "Open the dashboard",
            Action::Dashboard,
        ),
        (
            "Check your scripts",
            "Looks for old v1 code and common mistakes in the whole library. Nothing is run.",
            "Check the library",
            Action::Check,
        ),
    ];
    let mut action = None;
    ui.columns(cards.len(), |columns| {
        for (ui, (title, text, button, choice)) in columns.iter_mut().zip(cards) {
            widgets::card(ui, |ui| {
                ui.set_min_height(150.0);
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(tr(title))
                        .family(theme::semibold())
                        .size(17.0),
                );
                ui.label(tr(text));
                ui.add_space(8.0);
                if ui.button(tr(button)).clicked() {
                    action = Some(choice);
                }
            });
        }
    });
    action
}

fn pills(ui: &mut Ui, status: &Value) {
    let scripts = status["scripts"].as_u64().unwrap_or(0);
    let library = if scripts > 0 {
        (
            crate::trf("Library: {count} scripts", &[("count", &scripts)]),
            Tone::Ok,
        )
    } else {
        (tr("Library: no scripts found").to_string(), Tone::Warn)
    };
    let (engine, engine_tone) = match status["autohotkey"].as_str() {
        Some(_) => ("AutoHotkey v2: found", Tone::Ok),
        None => ("AutoHotkey v2: not found", Tone::Warn),
    };
    let (bridge, bridge_tone) = match status["bridge_up"].as_bool() {
        Some(true) => ("Bridge: running", Tone::Ok),
        _ => ("Bridge: off, starts with the first script", Tone::Warn),
    };
    ui.horizontal_wrapped(|ui| {
        widgets::pill(ui, &library.0, library.1);
        widgets::pill(ui, tr(engine), engine_tone);
        widgets::pill(ui, tr(bridge), bridge_tone);
    });
}

/// A key cap with a play mark: a key that starts something.
fn emblem(ui: &mut Ui) {
    let colors = theme::current(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 12.0, colors.accent);
    let cap = rect.shrink2(vec2(7.0, 7.0)).translate(vec2(0.0, -2.0));
    painter.rect(
        cap,
        8.0,
        colors.surface,
        Stroke::new(1.0, colors.border_strong),
        egui::StrokeKind::Inside,
    );
    let center = cap.center();
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x - 6.0, center.y - 9.0),
            Pos2::new(center.x + 10.0, center.y),
            Pos2::new(center.x - 6.0, center.y + 9.0),
        ],
        colors.accent,
        Stroke::NONE,
    ));
}

#[cfg(test)]
mod tests {
    use super::Welcome;

    #[test]
    fn the_startup_choice_is_remembered() -> std::io::Result<()> {
        let folder = std::env::temp_dir().join(format!("ahkcraft welcome {}", std::process::id()));
        let mut welcome = Welcome::new(folder.clone(), None);
        assert!(welcome.open);
        welcome.show_on_startup = false;
        welcome.remember()?;
        assert!(!Welcome::new(folder.clone(), None).open);
        // Asked for by name it opens all the same.
        assert!(Welcome::new(folder.clone(), Some(true)).open);
        welcome.show_on_startup = true;
        welcome.remember()?;
        assert!(Welcome::new(folder.clone(), None).open);
        std::fs::remove_dir_all(folder)
    }
}
