# AhkCraft

Storytold-beta window over the AutoHotkey v2 library. **Pure Rust** (`ahkcraft-core`, `ahkcraft-mcp`, `ahkcraft-app`). Scaffold 0.1.0, 2026-12-06.

Sandra started the AutoHotkey work in spring 2025. The `.ahk` files are the asset; since 2026-12-31 they live here in [`library/`](library/README.md) and are built into the program. `AutoHotkey64.exe` stays the engine. Scripts are started and stopped by the bridge, a small web server in the same programs, on port 10764. It keeps running when the window is closed.

Policy: [PRD](../mcp-central-docs/projects/ahkcraft/PRD.md). **No Python** in this repo's binaries. The linter and agent API are implemented in Rust (see plan **T3R**). Legacy `autohotkey-mcp` / `autohotkey-linter` are port references only.

## Run

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\start.ps1 -Smoke
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\craft-floor.ps1
```

`start.ps1` is vendored by `mcp-central-docs/scripts/sync-craft-scaffold.ps1` and refuses to open the window until the floor passes.

The scripts come from the first of these that exists: the folder in `AHKCRAFT_DEPOT` (it must contain `scriptlets`), `library/` of this checkout, or the built-in library, unpacked to `%USERPROFILE%\AhkCraft\library`. An update there never overwrites a script you changed or brings back one you deleted. `ahkcraft-mcp library` shows the folder in use.

## Bridge

Run starts the bridge if it is down. Quit never ends it.

```powershell
ahkcraft-mcp bridge start   # leave one running on its own
ahkcraft-mcp bridge stop    # end it; scripts keep running
ahkcraft-mcp bridge serve   # run it in this terminal
```

The dashboard is at `http://127.0.0.1:10764/dashboard`. The bridge listens on this PC only, refuses requests from other web sites, starts only scripts of the library, and stops exactly the script named. If another program has the port, it says which one and leaves it alone. `AHKCRAFT_BRIDGE_URL=http://127.0.0.1:<port>` moves it to another port. The bridge runs from a copy of the program in `%USERPROFILE%\AhkCraft\bridge`, so it never blocks an update.

A bridge that serves another library is refused, because it would run other files than the ones shown. That includes a `ScriptletCOMBridge.ahk` from `autohotkey-tools` that is still running: end it with `ahkcraft-mcp bridge stop`. What it did wrong is listed [here](crates/ahkcraft-core/tests/fixtures/legacy/README.md). Its `launcher.html` and `launcher_enhanced.html` do not work with this bridge; use the dashboard.

CLI and MCP (same commands as the window, full parity per plan): `ahkcraft-mcp list`, `run`, `stop`, `lint`, `lint-tree`, `library`, `bridge`, `status`, `scriptlet-ops`, `dev-ops`. MCP stdio:

```text
ahkcraft-mcp --automation-read-root <depot> --automation-write-root <depot> --mcp
```

**Interim debt:** `dev_ops` generate/help still call Python bridges until **T3R-b**. Do not add new Python dependencies.