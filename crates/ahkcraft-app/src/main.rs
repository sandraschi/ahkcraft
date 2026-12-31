//! AhkCraft window. Lists the library and drives the bridge, which is this program again,
//! started with `--bridge-serve`.
#![forbid(unsafe_code)]

mod app;
mod editor;
mod welcome;

use ahkcraft_core::{bridge_port, bridge_server, AhkError, SERVE_FLAG};
use craft_biz_ui::app::{Args, Shell};
use craft_biz_ui::catalog::Catalog;
use craft_biz_ui::{help, shell};
use std::fmt::Display;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::LazyLock;

static WORDS: LazyLock<Catalog> =
    LazyLock::new(|| Catalog::german(include_str!("../../../i18n/de.tsv")));

/// `text` in the language of the window. English is the key.
fn tr(text: &str) -> &str {
    WORDS.tr(text)
}

fn trf(text: &str, values: &[(&str, &dyn Display)]) -> String {
    WORDS.trf(text, values)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = if args.first().is_some_and(|arg| arg == SERVE_FLAG) {
        serve(&args)
    } else {
        window(args)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn serve(args: &[String]) -> Result<(), String> {
    let given = args.iter().skip_while(|arg| *arg != "--port").nth(1);
    let port = given.map_or_else(bridge_port, |text| {
        text.parse()
            .map_err(|_| AhkError::Input(format!("not a port: {text}")))
    });
    port.and_then(bridge_server::serve)
        .map_err(|e| e.to_string())
}

fn window(mut given: Vec<String>) -> Result<(), String> {
    let count = given.len();
    given.retain(|arg| arg != "--welcome");
    let asked = given.len() < count;
    let mut args = Args::parse_from(given)?;
    // Someone who names a page, or takes a picture of one, wants to see that page.
    let named = args.smoke
        || args.screenshot.is_some()
        || args.view.is_some()
        || args.select.is_some()
        || args.open_help.is_some();
    let welcome = if asked {
        Some(true)
    } else {
        named.then_some(false)
    };

    let folder = data_folder();
    let settings = shell::settings_path(&folder.join("ahkcraft"));
    if !settings.exists() {
        args.dark = args.dark.or(Some(true));
        args.lang = args.lang.or_else(|| Some("en".into()));
    }
    let app = app::AhkCraft::new(folder, welcome);
    let mut shell = Shell::new(app, Some(settings)).with_args(&args);
    if args.smoke {
        let missing = help::missing_sections(app::HELP_MD);
        if !missing.is_empty() {
            return Err(format!("HELP.md lacks {}", missing.join(", ")));
        }
        let report = shell.smoke()?;
        if report["library_found"] != true {
            return Err("no script library found".into());
        }
        println!("[ahkcraft] smoke ok {report}");
        return Ok(());
    }
    shell.run(args.size)
}

/// Where the window keeps its settings.
fn data_folder() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    base.or_else(std::env::home_dir)
        .unwrap_or_default()
        .join("ahkcraft")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_german_catalog_is_sound() {
        assert_eq!(WORDS.problems(), &[] as &[String]);
    }

    /// Every menu entry calls a tool that exists, with arguments it has, in both languages, and
    /// every label can be drawn.
    #[test]
    fn menus_match_the_tools() -> Result<(), String> {
        let folder = std::env::temp_dir().join(format!("ahkcraft menus {}", std::process::id()));
        let mut shell = Shell::new(app::AhkCraft::new(folder, Some(false)), None);
        shell.menu_check().map(|_| ())
    }
}
