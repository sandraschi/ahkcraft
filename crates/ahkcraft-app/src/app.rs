//! What AhkCraft adds to the shared window shell: its tools, pages and menus. The shell brings
//! the menu bar, help, command palette, skins, languages, zoom and chat.

use crate::build::Build;
use crate::editor::Open;
use crate::welcome::{Action, Welcome};
use crate::{tr, trf};
use ahkcraft_core::{
    call_tool, dispatch, keys_in_use, reads_only, resolve_depot, scriptlet_path, tools_schema,
    DispatchResult, ScriptletRow,
};
use craft_biz::bus::Bus;
use craft_biz_ui::app::{search_hit, AppMenus, Frame, NavEntry, SuiteApp, Wiring};
use craft_biz_ui::egui::{self, Key, Modifiers, RichText, Ui};
use craft_biz_ui::help::{AppInfo, Doc, HelpTab};
use craft_biz_ui::menu::{Item, Menu};
use craft_biz_ui::{widgets, Tone};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

pub const HELP_MD: &str = include_str!("../../../HELP.md");

const LIBRARY: usize = 0;
const CHECKS: usize = 1;
const SETUP: usize = 2;
const BUILD: usize = 3;

/// What waits for the answer about unsaved changes.
#[derive(Clone, Copy, PartialEq)]
enum Leave {
    Script,
    Window,
}

/// Key combinations with the names of the scripts that use them.
type Used = BTreeMap<String, Vec<String>>;

/// State of the bridge, the list of scripts and their keys.
type Fresh = Result<(Value, Vec<ScriptletRow>, Used), String>;

fn look() -> Fresh {
    let status = call_tool("ahkcraft_status", &json!({}), None);
    let listed = dispatch(ahkcraft_core::Command::List).map_err(|e| e.to_string())?;
    let mut scripts = match listed {
        DispatchResult::List { scriptlets, .. } => scriptlets,
        _ => Vec::new(),
    };
    scripts.sort_by_key(|row| row.name.to_lowercase());
    let used = resolve_depot().and_then(|depot| keys_in_use(&depot));
    Ok((status, scripts, used.map_err(|e| e.to_string())?))
}

pub struct AhkCraft {
    bus: Bus,
    status: Value,
    scripts: Vec<ScriptletRow>,
    used: Used,
    build: Build,
    category: String,
    open: Option<Open>,
    /// Picked while the open script has unsaved changes.
    next: Option<String>,
    checked: Option<Value>,
    welcome: Welcome,
    open_dashboard: bool,
    leave: Option<Leave>,
    /// A tool changed something since the last look.
    stale: bool,
    looking: Option<Receiver<Fresh>>,
    ctx: Option<egui::Context>,
}

impl AhkCraft {
    pub fn new(folder: PathBuf, welcome: Option<bool>) -> Self {
        Self {
            bus: Bus::new(folder.join("bus")),
            status: Value::Null,
            scripts: Vec::new(),
            used: Used::new(),
            build: Build::default(),
            category: String::new(),
            open: None,
            next: None,
            checked: None,
            welcome: Welcome::new(folder, welcome),
            open_dashboard: false,
            leave: None,
            stale: false,
            looking: None,
            ctx: None,
        }
    }

    fn changed(&self) -> bool {
        self.open.as_ref().is_some_and(Open::changed)
    }

    fn take(&mut self, fresh: Fresh) -> Result<(), String> {
        (self.status, self.scripts, self.used) = fresh?;
        Ok(())
    }

    /// Take the result of the last look, once it is there.
    fn collect(&mut self) -> Result<(), String> {
        match self.looking.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => Ok(()),
            Some(Err(TryRecvError::Disconnected)) => {
                self.looking = None;
                Ok(())
            }
            Some(Ok(fresh)) => {
                self.looking = None;
                self.take(fresh)
            }
        }
    }

    /// Closing the window or the script asks first if there are changes.
    fn ask_before_leaving(&mut self, ctx: &egui::Context) -> Result<(), String> {
        if self.changed() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leave = Some(Leave::Window);
        }
        let Some(leave) = self.leave else {
            return Ok(());
        };
        let mut done = false;
        let mut saved = Ok(String::new());
        let modal = egui::Modal::new(egui::Id::unique("ahkcraft.leave")).show(ctx, |ui| {
            ui.heading(trf("Save the changes to {name}?", &[("name", &self.id())]));
            ui.horizontal(|ui| {
                if widgets::primary(ui, tr("Save")).clicked() {
                    saved = self.save();
                    done = saved.is_ok();
                    self.leave = None;
                }
                done |= ui.button(tr("Discard changes")).clicked();
                if ui.button(tr("Cancel")).clicked() {
                    self.leave = None;
                }
            });
        });
        if done {
            self.open = None;
            self.leave = None;
            if leave == Leave::Window {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        } else if modal.should_close() {
            self.leave = None;
        }
        saved.map(|_| ())
    }

    fn id(&self) -> &str {
        self.open.as_ref().map_or("", |open| open.id.as_str())
    }

    /// Show a script in the editor, unless that would lose changes.
    fn pick(&mut self, id: &str) -> Result<(), String> {
        if self.changed() {
            self.next = (self.id() != id).then(|| id.to_string());
            return Ok(());
        }
        self.load(id)
    }

    fn load(&mut self, id: &str) -> Result<(), String> {
        self.next = None;
        let path = scriptlet_path(&resolve_depot().map_err(|e| e.to_string())?, id);
        let serial = self.open.as_ref().map_or(0, |open| open.serial + 1);
        self.open = Some(Open::read(id, path, serial)?);
        Ok(())
    }

    /// Entering a draft in the catalog moves its file.
    fn locate(&mut self) {
        if let (Some(open), Ok(depot)) = (self.open.as_mut(), resolve_depot()) {
            open.path = scriptlet_path(&depot, &open.id);
        }
    }

    fn script_args(&self, operation: &str) -> Value {
        json!({ "operation": operation, "script_id": self.id() })
    }

    fn check_args(&self) -> Value {
        let text = self.open.as_ref().map_or("", |open| open.text.as_str());
        json!({ "script_id": self.id(), "source": text })
    }

    fn library_page(&mut self, ui: &mut Ui, f: &mut Frame) {
        egui::Panel::left("scripts")
            .resizable(true)
            .default_size(340.0)
            .show(ui, |ui| self.script_list(ui, f));
        egui::CentralPanel::default().show(ui, |ui| self.editor(ui, f));
    }

    fn script_list(&mut self, ui: &mut Ui, f: &mut Frame) {
        let mut categories: Vec<&str> = self.scripts.iter().map(|s| s.category.as_str()).collect();
        categories.sort_unstable();
        categories.dedup();
        let all = tr("All categories");
        let shown = if self.category.is_empty() {
            all
        } else {
            &self.category
        };
        let mut chosen = None;
        let combo = egui::ComboBox::from_id_salt("category")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for name in std::iter::once("").chain(categories) {
                    let label = if name.is_empty() { all } else { name };
                    if ui.selectable_label(self.category == name, label).clicked() {
                        chosen = Some(name.to_string());
                    }
                }
            });
        combo
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr("Category")));
        if let Some(name) = chosen {
            self.category = name;
        }
        let mut picked = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut none = true;
                for row in &self.scripts {
                    let fields = [&*row.id, &*row.name, &*row.description, &*row.category];
                    let wanted = self.category.is_empty() || self.category == row.category;
                    if !wanted || !search_hit(&f.search, &fields) {
                        continue;
                    }
                    none = false;
                    ui.horizontal(|ui| {
                        let line = ui
                            .selectable_label(self.id() == row.id, &row.name)
                            .on_hover_text(&row.description);
                        if line.clicked() {
                            picked = Some(row.id.clone());
                        }
                        if row.running {
                            widgets::pill(ui, tr("running"), Tone::Ok);
                        }
                    });
                }
                if none {
                    widgets::empty_state(
                        ui,
                        tr("No scripts"),
                        tr("Change the search or the category."),
                    );
                }
            });
        if let Some(Err(e)) = picked.map(|id| self.pick(&id)) {
            f.toast(e, Tone::Danger);
        }
    }

    fn editor(&mut self, ui: &mut Ui, f: &mut Frame) {
        let Some(open) = &self.open else {
            let hint = tr("Pick a script on the left to read, check, edit or run it.");
            widgets::empty_state(ui, tr("No script open"), hint);
            return;
        };
        let row = self.scripts.iter().find(|row| row.id == open.id);
        let running = row.is_some_and(|row| row.running);
        ui.horizontal_wrapped(|ui| {
            ui.heading(row.map_or(open.id.as_str(), |row| row.name.as_str()));
            if running {
                widgets::pill(ui, tr("running"), Tone::Ok);
            }
            if open.changed() {
                widgets::pill(ui, tr("not saved"), Tone::Warn);
            }
        });
        if let Some(row) = row {
            ui.label(&row.description);
            if !row.hotkeys.is_empty() {
                ui.label(trf("Hotkeys: {keys}", &[("keys", &row.hotkeys)]));
            }
        }
        ui.label(RichText::new(open.path.display().to_string()).small());

        let mut discard = false;
        ui.horizontal_wrapped(|ui| {
            // What runs is the file, so changes have to be saved first.
            let run = ui.add_enabled(!open.changed(), egui::Button::new(tr("Run")));
            if run
                .on_disabled_hover_text(tr("Save first: the saved file is what runs."))
                .clicked()
            {
                f.run(
                    trf("Run {name}", &[("name", &open.id)]),
                    "scriptlet_ops",
                    self.script_args("run"),
                );
            }
            if ui.button(tr("Stop")).clicked() {
                f.run(
                    trf("Stop {name}", &[("name", &open.id)]),
                    "scriptlet_ops",
                    self.script_args("stop"),
                );
            }
            if ui.button(tr("Check")).clicked() {
                f.run(tr("Check"), "ahk_lint", self.check_args());
                f.goto(CHECKS);
            }
            let changed = open.changed();
            if ui
                .add_enabled(changed, egui::Button::new(tr("Save")))
                .clicked()
            {
                let args = json!({"operation": "save", "script_id": open.id, "source": open.text});
                f.run(tr("Save"), "scriptlet_ops", args);
            }
            discard = ui
                .add_enabled(changed, egui::Button::new(tr("Discard changes")))
                .clicked();
        });
        if let Some(next) = &self.next {
            let text = "Save or discard the changes before you open {name}.";
            widgets::pill(ui, &trf(text, &[("name", next)]), Tone::Warn);
        }
        if let Some(open) = self.open.as_mut() {
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut open.text)
                            .id_salt((&open.id, open.serial))
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    );
                });
        }
        if discard {
            let id = self.next.clone().unwrap_or_else(|| self.id().to_string());
            if let Err(e) = self.load(&id) {
                f.toast(e, Tone::Danger);
            }
        }
    }

    /// A script that was built opens in the editor.
    fn build_page(&mut self, ui: &mut Ui, f: &mut Frame) {
        let Some(built) = self.build.page(ui, &self.used) else {
            return;
        };
        self.stale = true;
        f.toast(
            tr("The script is ready. Read it before you run it."),
            Tone::Ok,
        );
        for warning in built["warnings"].as_array().into_iter().flatten() {
            f.toast(warning.as_str().unwrap_or_default(), Tone::Warn);
        }
        if let Some(count) = built["findings"].as_u64().filter(|count| *count > 0) {
            let text = trf("The check found {count} problems.", &[("count", &count)]);
            f.toast(text, Tone::Warn);
        }
        match self.pick(built["script_id"].as_str().unwrap_or_default()) {
            Ok(()) => f.goto(LIBRARY),
            Err(e) => f.toast(e, Tone::Danger),
        }
    }

    fn checks_page(&mut self, ui: &mut Ui, f: &mut Frame) {
        let about = tr("Looks for old v1 code and common mistakes. Nothing is run.");
        widgets::page_header(ui, tr("Checks"), about, |ui| {
            if widgets::primary(ui, tr("Check the library")).clicked() {
                f.run(tr("Check the library"), "ahk_lint", json!({}));
            }
        });
        let Some(report) = &self.checked else {
            widgets::empty_state(
                ui,
                tr("Nothing checked yet"),
                tr("Check the library, or one script from its page."),
            );
            return;
        };
        let none = Vec::new();
        let findings = report["findings"].as_array().unwrap_or(&none);
        ui.label(trf(
            "{label}: {count} findings",
            &[
                ("label", &report["label"].as_str().unwrap_or_default()),
                ("count", &findings.len()),
            ],
        ));
        let mut picked = None;
        let height = ui.text_style_height(&egui::TextStyle::Button) + 6.0;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, height, findings.len(), |ui, rows| {
                for finding in findings.get(rows).unwrap_or_default() {
                    let field = |name: &str| finding[name].as_str().unwrap_or_default();
                    let name = PathBuf::from(field("path"));
                    let name = name
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    ui.horizontal(|ui| {
                        let tone = match field("severity") {
                            "error" => Tone::Danger,
                            "warning" => Tone::Warn,
                            _ => Tone::Info,
                        };
                        widgets::pill(ui, field("severity"), tone);
                        let known = self.scripts.iter().any(|row| row.id == name);
                        let place = format!("{name}:{}", finding["line"]);
                        if ui
                            .add_enabled(known, egui::Button::new(place).small())
                            .clicked()
                        {
                            picked = Some(name);
                        }
                        ui.label(format!("{} {}", field("rule"), field("message")));
                    });
                }
            });
        if let Some(id) = picked {
            match self.pick(&id) {
                Ok(()) => f.goto(LIBRARY),
                Err(e) => f.toast(e, Tone::Danger),
            }
        }
    }

    fn setup_page(&mut self, ui: &mut Ui, f: &mut Frame) {
        let about = tr(
            "What AhkCraft uses on this PC. Colours, language and zoom are in Edit > Preferences.",
        );
        widgets::page_header(ui, tr("Setup"), about, |_| {});
        egui::ScrollArea::vertical().show(ui, |ui| {
            let missing = tr("not found");
            widgets::card(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::section(ui, tr("Script library"), None);
                ui.label(self.status["library"].as_str().unwrap_or(missing));
                ui.label(tr("Set AHKCRAFT_DEPOT to use another folder. It must contain a folder named scriptlets."));
            });
            widgets::card(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::section(ui, "AutoHotkey v2", None);
                ui.label(self.status["autohotkey"].as_str().unwrap_or(missing));
                ui.label(tr("Runs the scripts. Set AUTOHOTKEY_EXE if it is installed elsewhere."));
            });
            widgets::card(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::section(ui, tr("Bridge"), None);
                let up = self.status["bridge_up"] == true;
                let state = if up { "running" } else { "off" };
                ui.horizontal(|ui| {
                    widgets::pill(ui, tr(state), if up { Tone::Ok } else { Tone::Warn });
                    ui.label(self.status["bridge_url"].as_str().unwrap_or_default());
                });
                ui.label(tr("Starts and stops the scripts. It keeps running when this window is closed."));
                ui.horizontal(|ui| {
                    if ui.add_enabled(!up, egui::Button::new(tr("Start bridge"))).clicked() {
                        f.run(tr("Start bridge"), "ahk_bridge", json!({"operation": "start"}));
                    }
                    if ui.add_enabled(up, egui::Button::new(tr("Stop bridge"))).clicked() {
                        f.run(tr("Stop bridge"), "ahk_bridge", json!({"operation": "stop"}));
                    }
                    self.open_dashboard |= ui.button(tr("Open the dashboard")).clicked();
                });
            });
            widgets::card(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::section(ui, tr("For agents (MCP)"), None);
                ui.label(tr("Agents may read and write only in the two folders named here."));
                let library = self.status["library"].as_str().unwrap_or("LIBRARY");
                // The installer changes no PATH, so the full path is needed.
                let server = std::env::current_exe()
                    .map(|own| own.with_file_name("ahkcraft-mcp.exe"))
                    .ok()
                    .filter(|path| path.is_file())
                    .unwrap_or_else(|| "ahkcraft-mcp".into());
                let config = json!({"mcpServers": {"ahkcraft": {
                    "command": server,
                    "args": ["--mcp", "--automation-read-root", library, "--automation-write-root", library],
                }}});
                let text = serde_json::to_string_pretty(&config).unwrap_or_default();
                ui.monospace(&text);
                if ui.button(tr("Copy")).clicked() {
                    ui.ctx().copy_text(text);
                }
            });
        });
    }

    fn follow(&mut self, action: Action, f: &mut Frame) {
        match action {
            Action::Library => f.goto(LIBRARY),
            Action::Dashboard => self.open_dashboard = true,
            Action::Check => {
                f.run(tr("Check the library"), "ahk_lint", json!({}));
                f.goto(CHECKS);
            }
            Action::Help => f.open_help(HelpTab::GetStarted),
            Action::Enter => {}
        }
    }
}

impl SuiteApp for AhkCraft {
    fn name(&self) -> &'static str {
        "AhkCraft"
    }
    fn id(&self) -> &'static str {
        "ahkcraft"
    }
    fn tone(&self) -> Tone {
        Tone::Teal
    }
    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }
    fn tools(&self) -> Vec<Value> {
        tools_schema().as_array().cloned().unwrap_or_default()
    }
    fn call(&mut self, tool: &str, args: &Value) -> Result<Value, String> {
        let source = args["source"].as_str().unwrap_or_default();
        let saves = tool == "scriptlet_ops" && args["operation"] == "save";
        let script_id = args["script_id"].as_str().unwrap_or_default();
        self.locate();
        if let Some(open) = self
            .open
            .as_mut()
            .filter(|open| saves && open.is(script_id))
        {
            open.may_save(source)?;
        }
        let result = call_tool(tool, args, None);
        // The chat does not reload after its calls.
        self.stale |= !reads_only(tool, args);
        if result["success"] == false || result["found"] == false {
            let text = result["error"].as_str().or(result["message"].as_str());
            return Err(text.map_or_else(|| result.to_string(), str::to_string));
        }
        if tool == "ahk_lint" {
            self.checked = Some(result.clone());
        }
        if let Some(open) = self
            .open
            .as_mut()
            .filter(|open| saves && open.is(script_id))
        {
            open.was_saved(source);
            self.next = None;
        }
        Ok(result)
    }
    /// The first look happens at once, so that the first picture is complete. Later ones run
    /// beside the window: asking a bridge that is off takes a moment.
    fn reload(&mut self) -> Result<(), String> {
        self.stale = false;
        match self.ctx.clone() {
            None => self.take(look())?,
            Some(ctx) => {
                let (send, receive) = channel();
                self.looking = Some(receive);
                std::thread::spawn(move || {
                    // Nobody listens any more if a newer look has started.
                    send.send(look()).ok();
                    ctx.request_repaint();
                });
            }
        }
        self.locate();
        self.open.as_mut().map_or(Ok(()), Open::refresh)
    }
    fn nav(&self, _f: &Frame) -> Vec<NavEntry> {
        vec![
            NavEntry::new("▶", tr("Library")).view(LIBRARY),
            NavEntry::new("✚", tr("Build")).view(BUILD),
            NavEntry::new("✔", tr("Checks")).view(CHECKS),
            NavEntry::new("⚙", tr("Setup")).view(SETUP),
        ]
    }
    fn view(&mut self, ui: &mut Ui, view: usize, f: &mut Frame) {
        if self.ctx.is_none() {
            self.ctx = Some(ui.ctx().clone());
        }
        let fresh = if self.stale {
            self.reload()
        } else {
            self.collect()
        };
        if let Err(e) = fresh {
            f.toast(e, Tone::Danger);
        }
        let ctx = ui.ctx().clone();
        if let Err(e) = self.ask_before_leaving(&ctx) {
            f.toast(e, Tone::Danger);
        }
        match self.welcome.show(ui.ctx(), &self.status) {
            Ok(Some(action)) => self.follow(action, f),
            Ok(None) => {}
            Err(e) => f.toast(e, Tone::Danger),
        }
        match view {
            BUILD => self.build_page(ui, f),
            CHECKS => self.checks_page(ui, f),
            SETUP => self.setup_page(ui, f),
            _ => self.library_page(ui, f),
        }
        if std::mem::take(&mut self.open_dashboard) {
            match self.call("ahk_bridge", &json!({"operation": "start"})) {
                Ok(_) => {
                    let url = self.status["bridge_url"].as_str().unwrap_or_default();
                    ui.ctx()
                        .open_url(egui::OpenUrl::new_tab(format!("{url}/dashboard")));
                }
                Err(e) => f.toast(e, Tone::Danger),
            }
        }
    }
    fn chat(&self) -> bool {
        true
    }
    fn chat_selection(&mut self, _view: usize) -> Option<Value> {
        let open = self.open.as_ref()?;
        Some(json!({
            "script_id": open.id,
            "path": open.path,
            "not_saved": open.changed(),
            "source": open.text,
        }))
    }
    fn chat_call_reads_only(&self, tool: &str, args: &Value) -> Option<bool> {
        Some(reads_only(tool, args))
    }
    fn chat_confirm_note(&self, _tool: &str, args: &Value) -> Option<String> {
        let note = match args["operation"].as_str()? {
            "run" => "Runs real AutoHotkey code: it can press keys, move the mouse and type.",
            "save" => "Replaces the script. The previous text stays beside it as a .bak file.",
            _ => return None,
        };
        Some(tr(note).to_string())
    }
    fn bus(&self) -> &Bus {
        &self.bus
    }
    fn wiring(&self) -> Wiring {
        (Vec::new(), Vec::new())
    }
    fn status_info(&self) -> String {
        let state = if self.status["bridge_up"] == true {
            "Bridge: running"
        } else {
            "Bridge: off"
        };
        let count = trf("{count} scripts", &[("count", &self.scripts.len())]);
        format!("{count} | {}", tr(state))
    }
    fn smoke_tool(&self) -> &'static str {
        "ahkcraft_status"
    }
    fn icon_png(&self) -> Option<&'static [u8]> {
        Some(include_bytes!("../../../assets/mark.png"))
    }
    fn select(&mut self, key: &str) {
        // A name that does not exist leaves the editor empty, which shows.
        self.load(key).ok();
    }
    fn copy_text(&self, _view: usize) -> Option<String> {
        Some(self.open.as_ref()?.text.clone())
    }
    fn save(&mut self) -> Result<String, String> {
        let Some(open) = self.open.as_ref().filter(|open| open.changed()) else {
            return Ok(tr("No changes to save").to_string());
        };
        let args = json!({"operation": "save", "script_id": open.id, "source": open.text});
        self.call("scriptlet_ops", &args)?;
        Ok(tr("Saved").to_string())
    }
    fn close(&mut self) {
        if self.changed() {
            self.leave = Some(Leave::Script);
        } else {
            self.open = None;
        }
    }
    fn menus(&self, _f: &Frame) -> AppMenus {
        let open = self.open.is_some();
        let changed = self.changed();
        let script = |label, operation: &str| {
            Item::run(tr(label), "scriptlet_ops", self.script_args(operation))
        };
        let up = self.status["bridge_up"] == true;
        let bridge = |label, operation: &str| {
            Item::run(tr(label), "ahk_bridge", json!({ "operation": operation }))
        };
        let insert = vec![
            Item::view(tr("Build a script"), BUILD),
            Item::form(
                tr("New Script from a Description..."),
                "ahk_dev_ops",
                &[("operation", "generate")],
            ),
        ];
        let modify = vec![
            Item::run(tr("Check Script"), "ahk_lint", self.check_args())
                .key(Modifiers::NONE, Key::F7)
                .enabled(open),
            Item::form(
                tr("Add to the Catalog..."),
                "scriptlet_ops",
                &[("operation", "promote"), ("script_id", self.id())],
            )
            .enabled(open),
        ];
        let commands = vec![
            script("Run Script", "run")
                .key(Modifiers::NONE, Key::F9)
                .enabled(open && !changed),
            script("Stop Script", "stop")
                .key(Modifiers::SHIFT, Key::F9)
                .enabled(open),
            Item::sep(),
            Item::run(tr("Check the library"), "ahk_lint", json!({}))
                .key(Modifiers::SHIFT, Key::F7),
            Item::sep(),
            bridge("Start bridge", "start").enabled(!up),
            bridge("Stop bridge", "stop").enabled(up),
            Item::action(tr("Open the dashboard"), "dashboard"),
        ];
        AppMenus {
            middle: vec![
                Menu::new(tr("Insert"), insert).id("insert"),
                Menu::new(tr("Modify"), modify).id("modify"),
                Menu::new(tr("Commands"), commands).id("commands"),
            ],
            window: vec![
                Item::view(tr("Library"), LIBRARY),
                Item::view(tr("Build"), BUILD),
                Item::view(tr("Checks"), CHECKS),
                Item::view(tr("Setup"), SETUP),
            ],
            help: vec![Item::action(tr("Welcome Screen..."), "welcome")],
            ..AppMenus::default()
        }
    }
    fn menu_action(&mut self, id: &str, _f: &mut Frame) {
        match id {
            "welcome" => self.welcome.open = true,
            "dashboard" => self.open_dashboard = true,
            _ => {}
        }
    }
    fn info(&self) -> AppInfo {
        let crates = include_str!(concat!(env!("OUT_DIR"), "/third_party.tsv"));
        AppInfo {
            name: self.name().into(),
            version: self.version().into(),
            description: tr("Find, check, edit and run your AutoHotkey v2 scripts on this PC.")
                .into(),
            license: "MIT OR Apache-2.0".into(),
            repository: "https://github.com/sandraschi/ahkcraft".into(),
            commit: env!("AHKCRAFT_COMMIT").into(),
            built: env!("AHKCRAFT_BUILT").into(),
            safety: "Safe Rust: no unsafe code in AhkCraft's own crates".into(),
            third_party: crates
                .lines()
                .filter_map(|line| {
                    let mut parts = line.split('\t').map(str::to_string);
                    Some((parts.next()?, parts.next()?, parts.next()?))
                })
                .collect(),
        }
    }
    fn docs(&self) -> Vec<Doc> {
        let doc = |title: &str, path: &str, text| Doc::embedded(title, path.into(), text);
        vec![
            doc("HELP", "HELP.md", HELP_MD),
            doc("README", "README.md", include_str!("../../../README.md")),
            doc("PRD", "docs/PRD.md", include_str!("../../../docs/PRD.md")),
            doc(
                "Plan",
                "docs/TIERED_PLAN.md",
                include_str!("../../../docs/TIERED_PLAN.md"),
            ),
            doc(
                "Tools",
                "docs/TOOLS.md",
                include_str!("../../../docs/TOOLS.md"),
            ),
            doc(
                "Gaps",
                "docs/gaps.md",
                include_str!("../../../docs/gaps.md"),
            ),
            doc(
                "Changes",
                "CHANGELOG.md",
                include_str!("../../../CHANGELOG.md"),
            ),
        ]
    }
    fn help_md(&self) -> Option<&'static str> {
        Some(HELP_MD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the window stays open when the user closes it.
    fn stays_open(app: &mut AhkCraft) -> bool {
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        let mut output = ctx.run_ui(input, |ui| {
            app.ask_before_leaving(ui.ctx()).ok();
        });
        output.textures_delta.clear();
        output.viewport_output.values().any(|viewport| {
            viewport
                .commands
                .contains(&egui::ViewportCommand::CancelClose)
        })
    }

    #[test]
    fn typed_text_survives_clicks_and_closing() -> Result<(), Box<dyn std::error::Error>> {
        let folder = std::env::temp_dir().join(format!("ahkcraft app {}", std::process::id()));
        std::fs::create_dir_all(&folder)?;
        let path = folder.join("demo.ahk");
        std::fs::write(&path, "old")?;
        let mut app = AhkCraft::new(folder.clone(), Some(false));
        app.open = Some(Open::read("demo", path, 0)?);
        assert!(!stays_open(&mut app));

        let text = |app: &AhkCraft| app.open.as_ref().map(|open| open.text.clone());
        if let Some(open) = app.open.as_mut() {
            open.text = "typed".into();
        }
        app.pick("demo")?;
        assert_eq!(text(&app).as_deref(), Some("typed"));
        app.pick("another")?;
        assert_eq!(text(&app).as_deref(), Some("typed"));
        app.close();
        assert_eq!(text(&app).as_deref(), Some("typed"));
        app.leave = None;
        assert!(stays_open(&mut app));
        std::fs::remove_dir_all(folder)?;
        Ok(())
    }
}
