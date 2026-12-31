# Architecture

## Crates

| Crate | Owns |
|---|---|
| `ahkcraft-core` | Library and catalog, linter, bridge server and client, process list, the tool table (`tools.rs`) |
| `ahkcraft-mcp` | Command line and MCP server (stdio) |
| `ahkcraft-app` | The window: pages, menus and welcome screen on the shared shell `craft-biz-ui` |
| `xtask` | The checks |

Window, chat and MCP server run every tool through `ahkcraft_core::call_tool`. The command line calls the same functions.

## Script library

`library/` is built into the programs by `crates/ahkcraft-core/build.rs`. `AHKCRAFT_DEPOT` names the folder to use; it is an error if that has no `scriptlets`. Without it the first that exists is used: `library/` of a source checkout, or the unpacked copy in `%USERPROFILE%\AhkCraft\library`. An update of the copy never overwrites a script you changed or brings back one you deleted.

## Bridge

The bridge is one of the two programs again, started with `--bridge-serve`. It listens on `127.0.0.1:10764`.

- It refuses requests from other web sites, starts only scripts of the library, and stops exactly the script named.
- If another program has the port, it says which one and leaves it alone.
- It runs from a copy of the program in `%USERPROFILE%\AhkCraft\bridge`, so it never blocks an update. A bridge of an older version is replaced at the next Run or Stop; scripts keep running.
- It is started directly, without PowerShell or another script host, and does not inherit open files of the program that started it.
- Its addresses are `/`, `/status`, `/scriptlets`, `/run/<name>`, `/stop/<name>`, `/dashboard`, `/exit`, `/restart` and `/api/status`.

A bridge that serves another library is refused, because it would run other files than the ones shown. That includes a `ScriptletCOMBridge.ahk` from `autohotkey-tools` that is still running: end it with `ahkcraft-mcp bridge stop`. What it did wrong is listed [here](../crates/ahkcraft-core/tests/fixtures/legacy/README.md). Its `launcher.html` and `launcher_enhanced.html` do not work with this bridge; use the dashboard.

## Limits for agents

The MCP server needs a read folder and a write folder. A path is resolved before it is compared, so a link that leads out of the folder does not count as inside, and a path with `..` is refused. The server unpacks the script library only if its place is inside the write folder. Listing, reading, checking, running and stopping need the library inside the read folder; `save` and `promote` need it inside the write folder. Not limited by the two folders: `ahk_bridge`, which starts and stops the bridge, and `ahkcraft_status`, which names the library folder and counts the scripts. Starting the bridge also puts its copy into `%USERPROFILE%\AhkCraft\bridge`. A script that an agent runs is a normal program and can do what you can do. The window has no such limits: there you are the one who clicks.

## Files on this PC

| Place | What |
|---|---|
| `%USERPROFILE%\AhkCraft\library` | Unpacked script library |
| `%USERPROFILE%\AhkCraft\bridge` | Copy of the program that runs as bridge |
| `%LOCALAPPDATA%\ahkcraft\ui.json` | Settings of the window |
| `%LOCALAPPDATA%\ahkcraft\welcome_hide.flag` | Exists when the welcome screen is off |
| `%LOCALAPPDATA%\ahkcraft\bus` | Messages from and to other Craft apps |
