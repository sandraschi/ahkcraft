# AhkCraft plan

Requirements: [PRD.md](PRD.md). The move of the older repositories is planned in detail in [ABSORPTION_PLAN.md](ABSORPTION_PLAN.md); its phases are named here. The plan as first written on 2026-12-06 is kept in `mcp-central-docs`, `projects/ahkcraft/PLAN.md`.

## T0 - Specification

- [x] Requirements, plan, survey of crates.io, go for the scaffold (2026-12-06)

## T1 - Floor and catalog

- [x] The list comes from disk, so it shows when the bridge is down (2026-12-06)
- [x] Run and Stop go through the bridge, which is started if it is down (2026-12-06)
- [x] Closing the window ends neither the bridge nor a script (2026-12-06)

## T2 - Linter in the window

- [x] Findings in window and command line; a missing checker is an error, not a clean result (2026-12-06, first with Python, replaced by T3R-a)

## T3 - MCP

- [x] `scriptlet_ops` and `ahk_dev_ops`; no start without read and write folder (2026-12-06)
- [x] Read and write folders work on Windows; before, everything was refused (2026-12-31)
- [x] `ahkcraft_status`, `ahk_lint`, `ahk_bridge` and saving a script as agent tools (2026-12-31)

## T3R - Pure Rust

### T3R-a - Linter

- [x] Rules `v1_to_v2.json`, W001-W010, S003, S005, S010-S012, S020-S021, commands, renamed functions, object model (2026-12-06)

Complex `handler` rules are skipped, as in the old linter.

### T3R-b - Developer tools (absorption phase 3)

- [x] `help` in Rust (2026-12-31)
- [x] `generate` in Rust with a local model, writing only under `scriptlets/ai_generated/` (2026-12-31)
- [x] Remove `python_bridge.rs`, `scripts/ahk-generate-bridge.py`, `scripts/ahk-help-bridge.py` (2026-12-31)
- [ ] Prompt collection, personas, refine, macros, MCP prompts and resources

### T3R-c - Cutover (absorption phase 6)

- [ ] Agent programs use `ahkcraft-mcp` instead of `autohotkey-mcp` and `autohotkey-linter`
- [ ] Ports 10746, 10747, 11076 and 11077 are free

## T4 - Standalone

- [x] Script library lives here (absorption phase 1, 2026-12-31)
- [x] Bridge in Rust, in use on port 10764 (absorption phase 2, 2026-12-31)

## T5 - Window

- [x] Shared shell with menus, Help Center, palette, chat, zoom and skins (2026-12-31)
- [x] Welcome screen, category filter, search, editor that saves, dashboard in the menu (2026-12-31)
- [ ] Overview of hotkeys with collisions (absorption phase 4)

## T6 - Release 0.2.0 (absorption phase 5)

- [x] An update replaces a bridge of an older version; done by the program at the next Run instead of the installer, so it also works without installer (2026-12-31)
- [x] `.mcpb` bundle (2026-12-31)
- [x] Tried in Windows Sandbox with only AutoHotkey v2, 20 of 20 checks (2026-12-31)
- [x] Published as pre-release 0.2.0, with Sandra's go (2026-12-31)

## Do not

- End the bridge or a script when the window closes.
- Run scripts of the library on the third-party `ahk` interpreter.
- Add Python, `uv`, FastMCP or calls to the old repositories.
