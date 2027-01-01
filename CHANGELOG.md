# Changelog

Newest first.

## Unreleased

### Added

- Build: a page that makes a script from choices (what starts it, what it does, in which program). Simple scripts come from tested parts and need no language model; extra wishes go to the model on this PC. Also as `ahkcraft-mcp build` and the tool `ahk_build`.
- Craft Apps: a table of the craft apps installed on this PC, with their versions (Ctrl+Alt+Shift+V).
- Screen Pranks, written new: a boss key that hides everything behind a spreadsheet (Ctrl+Alt+Z), a fake blue screen (Ctrl+Alt+Shift+W) and ants on the screen (Ctrl+Alt+Shift+A).
- iPad Scroll Widget: Export chat with Claude Desktop in front lists the recent Claude Code chats and saves the one you pick as Markdown. Ordinary Claude chats are not stored on the PC and are not listed.

### Fixed

- iPad Scroll Widget: quick rail, export chat and snap moved to Ctrl+Alt+Shift+Q, E and M. The old keys blocked @, the euro sign and the micro sign on a German keyboard.
- Quick Notes: a Format command changes only the selection or its lines, no longer the whole note. A deleted note goes to the Recycle Bin and stays deleted. Ctrl+Alt+N no longer opens a second window, a note that cannot be read no longer takes the text of the one before, and the list of notes is filled. Backups are made only when something changed, at most once an hour.
- System Shortcuts: shutdown, restart and sign out ask first. File extensions, Recycle Bin, Device Manager and Disk Cleanup moved to Ctrl+Alt+Shift+F, B, G and C. Win+L and the taskbar functions, which did not work, are gone.
- Tetris: a landed piece no longer hangs the game.

### Removed

- 47 of the 69 scripts: they showed invented numbers, did nothing, did less than Windows, could disturb or lose work, or were made for one PC. Reasons in [LIBRARY_PLAN.md](docs/LIBRARY_PLAN.md). An update does not delete copies you already have.

## 0.2.0 - 2026-12-31

### Added

- New window on the shared Craft shell: Library, Checks and Setup pages, Help Center, command palette, skins, zoom, remembered settings, chat with a model you set up.
- Welcome screen with three starting points and the state of library, AutoHotkey and bridge. Switch it off there; Help > Welcome Screen brings it back.
- Edit and save scripts. The previous text stays beside the script as `.ahk.bak`. Closing asks about unsaved changes, and a file that another program changed is not replaced without a word.
- Search and category filter; the page of a script shows description, hotkeys and whether it runs.
- Agent tools `ahkcraft_status`, `ahk_lint` and `ahk_bridge`, and `save` in `scriptlet_ops`. `ahkcraft-mcp commands` lists all tools.
- New scripts from a description and help for AutoHotkey v2 work without Python. The description goes only to a language model program on this PC.
- The script library is part of the program. An update keeps your changes.
- The bridge is part of the program: `ahkcraft-mcp bridge start`, `stop`, `serve`. After an update the next Run replaces a bridge of an older version; your scripts keep running.
- Bundle for Claude Desktop (`.mcpb`). It asks for the folder with your scripts and unpacks the library there if that is the usual place.
- Documents: requirements, plan, tools, architecture, configuration, development, languages, known gaps.

### Changed

- The bridge is written in Rust and replaces `ScriptletCOMBridge.ahk` on port 10764.
- German texts have real umlauts.
- The installer asks you to close AhkCraft, or the agent program that uses it, instead of failing on a file in use.
- Agents can run and stop only scripts inside the folders they were given. `AHKCRAFT_DEPOT` with a wrong folder is an error; it used to be ignored.
- AutoHotkey is also found when it is installed for one user only.

### Fixed

- Agents can read and change scripts inside the folders they were given. On Windows every such call was refused. Paths with `..` are refused.
- Stop ends exactly the named script, not every script with a similar name.
- Running scripts are reported as running.
- Scripts that used functions AutoHotkey v2 does not have.
- The check finds variables that are set and never read. It missed almost all of them. Long lines are measured in characters, so an umlaut no longer counts twice.
- `start.ps1` opens the window again.

## 0.1.0 - 2026-12-06

### Added

- First scaffold: window, command line and MCP server over the AutoHotkey library, Rust linter.
