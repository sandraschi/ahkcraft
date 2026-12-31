# AhkCraft 0.2.0

The first published version. You need Windows 10 or 11 and [AutoHotkey v2](https://www.autohotkey.com/) to run scripts.

Take `ahkcraft-0.2.0-setup.exe`. The programs are not signed, so Windows may warn you: [INSTALL.md](https://github.com/sandraschi/ahkcraft/blob/master/INSTALL.md) says what to do and what the other files are for.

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

Known limits: [docs/gaps.md](https://github.com/sandraschi/ahkcraft/blob/master/docs/gaps.md)
