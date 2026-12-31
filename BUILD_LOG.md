# AhkCraft build log

Newest first.

## 2026-12-31 - 0.2.0 (published as pre-release)

- **Published**: [v0.2.0](https://github.com/sandraschi/ahkcraft/releases/tag/v0.2.0), built from commit 0bd8bf2 with `scripts/release.ps1 -Publish`. The checksums on GitHub match the local files.
- **Checks**: format, lints and 42 tests in the release script; craft gates 6 of 6; craft floor ok.
- **Installer audit**: `TAURI_PRODUCTION_PITFALLS.md` sections A to J read. They are about Tauri, a web frontend and a Python backend, which AhkCraft does not have. Section I (files in use) applies: the installer asks to close the window and any program that uses `ahkcraft-mcp.exe`; the bridge runs from its own copy.
- **Clean PC**: Windows Sandbox, no network, no Visual C++ runtime, only AutoHotkey 2.0.19. 20 of 20 checks: bundle server with an empty profile (5 tools, library unpacked), silent install, installed file equals shipped file, run and stop, dashboard, foreign web site refused, window opens and closes without a console, bridge and script outlive the window, install over a running bridge with a changed script kept, installer stops while an agent uses the program, uninstall keeps the scripts.
- **Independent review**: a second agent found 9 things. Fixed: 8. Documented: starting the bridge writes its copy outside an agent's write folder. The fixes were not reviewed again.

| File | Bytes |
|---|---|
| ahkcraft-0.2.0-setup.exe | 8,254,791 |
| ahkcraft-app.exe | 24,144,896 |
| ahkcraft-mcp.exe | 6,035,968 |
| ahkcraft-v0.2.0.mcpb | 2,396,689 |
| ahkcraft-0.2.0-windows-x64-portable.zip | 11,974,513 |

### Problems found while preparing

- The programs needed `VCRUNTIME140.dll` and would not have started on a fresh Windows (fleet bug BUG-141). The C runtime is now built in: `.cargo/config.toml`.
- The bridge was started through a hidden PowerShell, which the Craft rules forbid and antivirus programs distrust. It is now started directly.
- `scripts/craft-floor.ps1` looked for menus only in AhkCraft's own source, not in the shared shell, so `start.ps1` refused to open the window.
- The bundle did not start on a PC without an unpacked library.

### Not verified

- The bundle inside Claude Desktop itself.
- The message boxes of the installer; it was only run silently.
- Reaction of antivirus programs and SmartScreen.
- Update from an installed 0.1.0. That a bridge of an older version is replaced is covered by a test.
