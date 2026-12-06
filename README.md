# AhkCraft

Storytold-beta window over the AutoHotkey v2 library. Scaffold 0.1.0, 2026-12-06.

Sandra started the AutoHotkey work in spring 2025. The `.ahk` files stay the asset. `AutoHotkey64.exe` stays the engine. `ScriptletCOMBridge.ahk` stays the process on port 10764, including when this window is closed.

## Run

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\start.ps1 -Smoke
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\craft-floor.ps1
```

`start.ps1` is vendored by `mcp-central-docs/scripts/sync-craft-scaffold.ps1` and refuses to open the window until the floor passes.

The depot is the sibling repo `autohotkey-tools`, or `AHKCRAFT_DEPOT` when that variable points at a folder that contains `scriptlets`.
