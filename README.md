# AhkCraft

Storytold-beta window over the AutoHotkey v2 library. **Pure Rust** (`ahkcraft-core`, `ahkcraft-mcp`, `ahkcraft-app`). Scaffold 0.1.0, 2026-12-06.

Sandra started the AutoHotkey work in spring 2025. The `.ahk` files stay the asset in `autohotkey-tools`. `AutoHotkey64.exe` stays the engine. `ScriptletCOMBridge.ahk` stays the process on port 10764, including when this window is closed.

Policy: [PRD](../mcp-central-docs/projects/ahkcraft/PRD.md). **No Python** in this repo's binaries. The linter and agent API are implemented in Rust (see plan **T3R**). Legacy `autohotkey-mcp` / `autohotkey-linter` are port references only.

## Run

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\start.ps1 -Smoke
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\craft-floor.ps1
```

`start.ps1` is vendored by `mcp-central-docs/scripts/sync-craft-scaffold.ps1` and refuses to open the window until the floor passes.

The depot is the sibling repo `autohotkey-tools`, or `AHKCRAFT_DEPOT` when that variable points at a folder that contains `scriptlets`.

CLI and MCP (same commands as the window, full parity per plan): `ahkcraft-mcp list`, `run`, `stop`, `lint`, `lint-tree`, `status`, `scriptlet-ops`, `dev-ops`. MCP stdio:

```text
ahkcraft-mcp --automation-read-root <depot> --automation-write-root <depot> --mcp
```

Run starts the bridge if it is down. Quit never calls `/exit`.

**Interim debt:** `dev_ops` generate/help still call Python bridges until **T3R-b**. Do not add new Python dependencies.