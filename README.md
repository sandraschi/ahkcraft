# AhkCraft

A Windows workstation for AutoHotkey v2 scripts: find, read, check, edit and run them from one window, from the command line or through an AI agent. For people who have more small scripts than they can remember.

Sandra started the AutoHotkey work in spring 2025. The `.ahk` files are the asset; since 2026-12-31 they live here in [`library/`](library/README.md) and are built into the program. `AutoHotkey64.exe` stays the engine; AhkCraft does not rebuild AutoHotkey.

## Status

Version 0.2.0 (2026-12-31), first scaffold 2026-12-06, Storytold beta. Changes are in [CHANGELOG.md](CHANGELOG.md), known limits in [docs/gaps.md](docs/gaps.md).

| Feature | State | Where |
|---|---|---|
| Script library with search and categories | Implemented | window, CLI, MCP |
| Run and stop scripts through the bridge | Implemented | window, CLI, MCP, dashboard |
| Check scripts for v1 code and mistakes (Rust linter) | Implemented | window, CLI, MCP |
| Edit and save a script, previous text kept as `.bak` | Implemented | window, MCP |
| Dashboard in the browser | Implemented | bridge |
| Welcome screen, Help Center, command palette, skins, zoom, English and German | Implemented | window |
| Chat that can use the tools | Partial: needs a model you set up; changes ask first | window |
| New script from a description | Implemented; needs a language model on this PC (Ollama or LM Studio) | window, CLI, MCP |
| Help for writing AutoHotkey v2 | Implemented | CLI, MCP |
| Hotkey overview with collisions | Planned | window |
| Prompt collection and text macros of the old agent server | Planned | CLI, MCP |
| Installer, plain programs and bundle for Claude Desktop | Implemented; not signed | [releases](https://github.com/sandraschi/ahkcraft/releases) |

## Screenshot

![Library page with a script open](docs/screenshots/library.png)

![Welcome screen](docs/screenshots/welcome.png)

The pictures show the script library that comes with the program.

## What it does

- Shows every script with its description, category and hotkeys, and finds it as you type.
- Starts and stops scripts, and shows which ones are running.
- Finds old v1 code and common mistakes without running anything.
- Lets you edit a script and keeps the previous text beside it.
- Shows all scripts as cards in the browser, also while the window is closed.
- Never overwrites a script you changed, and never brings back one you deleted, when the program is updated.
- Gives an AI agent the same functions, limited to the folders you name.

## Download and install

Take `ahkcraft-<version>-setup.exe` from the [releases page](https://github.com/sandraschi/ahkcraft/releases); it installs for your account only and needs no administrator. If the page has no 0.2.0 yet, build it from source (below). Windows warns about unsigned programs; what to do then, and what the other files are for: [INSTALL.md](INSTALL.md). To run scripts you also need [AutoHotkey v2](https://www.autohotkey.com/); browsing, checking and editing work without it.

## Quick start

1. Check the setup without opening a window:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\start.ps1 -Smoke
   ```

2. Open the window with `.\start.ps1`. It refuses to open until the checks pass.
3. On the welcome screen choose **Open the library** and pick a script.
4. Read what it does, press **Check**, then **Run**.
5. Press **Stop** when you are done. Closing the window does not stop a script.

`start.ps1` is shared by the Craft apps and copied in from their common documentation. The full check is `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\craft-floor.ps1`.

The scripts come from the folder in `AHKCRAFT_DEPOT`, if that is set (it must contain `scriptlets`), else from `library/` of this checkout, or the built-in library, unpacked to `%USERPROFILE%\AhkCraft\library`. `ahkcraft-mcp library` shows the folder in use.

## Bridge

The bridge is a small web server in the same programs, on port 10764. It starts and stops the scripts. Run starts it if it is down, and it keeps running when the window is closed; Quit never ends it.

```powershell
ahkcraft-mcp bridge start   # leave one running on its own
ahkcraft-mcp bridge stop    # end it; scripts keep running
ahkcraft-mcp bridge serve   # run it in this terminal
```

The dashboard is at `http://127.0.0.1:10764/dashboard`. The bridge listens on this PC only and refuses requests from other web sites. How it works, and why it refuses a bridge with another library: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## For agents (MCP)

```json
{
  "mcpServers": {
    "ahkcraft": {
      "command": "ahkcraft-mcp",
      "args": ["--mcp", "--automation-read-root", "<library>", "--automation-write-root", "<library>"]
    }
  }
}
```

`<library>` is the folder that `ahkcraft-mcp library` prints; the Setup page of the window shows this text ready to copy, with the full path of `ahkcraft-mcp.exe` (the installer does not add it to PATH). Without both folders the server does not start. The command line has the same functions: `list`, `run`, `stop`, `lint`, `lint-tree`, `commands`, `library`, `bridge`, `status`, `scriptlet-ops`, `dev-ops`. All tools: [docs/TOOLS.md](docs/TOOLS.md).

## Documentation

| File | What it holds |
|---|---|
| [INSTALL.md](INSTALL.md) | Installing, updating, removing |
| [HELP.md](HELP.md) | How to use the app; the same text is in Help |
| [CHANGELOG.md](CHANGELOG.md), [CHANGELOG_LATEST.md](CHANGELOG_LATEST.md) | What changed |
| [docs/PRD.md](docs/PRD.md) | What the app is for and what it must do |
| [docs/TIERED_PLAN.md](docs/TIERED_PLAN.md) | Roadmap |
| [docs/ABSORPTION_PLAN.md](docs/ABSORPTION_PLAN.md) | How the older AutoHotkey repositories move in, phase by phase |
| [docs/TOOLS.md](docs/TOOLS.md), [docs/commands.md](docs/commands.md) | Agent tools and command line |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Crates, bridge, where files are kept |
| [docs/CONFIGURATION.md](docs/CONFIGURATION.md) | Environment variables, settings files, window options |
| [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) | Building, checks, dependencies |
| [docs/gaps.md](docs/gaps.md) | Known limits |
| [docs/i18n.md](docs/i18n.md) | Languages and their state |
| [library/README.md](library/README.md) | The script library |
| [AGENTS.md](AGENTS.md), [llms.txt](llms.txt) | For coding agents |
| [ATTRIBUTION.md](ATTRIBUTION.md) | Origin and licence of pictures and foreign scripts |

## Part of the Craft family

DevCraft is the cockpit for repositories, WinCraft looks after Windows, CoderCraft is the code editor. AhkCraft keeps to AutoHotkey. More in [HELP.md](HELP.md), Other Crafts.

## Build from source

Rust is needed; the version is in `rust-toolchain.toml`.

```powershell
cargo build --release
```

**No Python** belongs in this repository's programs; the linter and the agent tools are written in Rust. Do not add Python dependencies. The older `autohotkey-mcp` and `autohotkey-linter` are references for porting only. Checks and details: [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## License

MIT or Apache-2.0, at your option: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
