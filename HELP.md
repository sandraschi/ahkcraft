# AhkCraft help

## Get Started

AhkCraft is the **Rust** window in front of the AutoHotkey v2 library. Open it with `start.ps1` from this repo. The bridge on port 10764 is a separate process of the same program. It keeps running when you close the window.

Sandra started the AutoHotkey work in spring 2025.

### First steps

1. **Check the setup.** Run `.\start.ps1 -Smoke`. It checks the window and the CLI without
   opening a window; `start.ps1` refuses to open the window until this floor passes.
2. **Open the window.** Run `.\start.ps1`. The scriptlet list fills from the script library: the
   folder `AHKCRAFT_DEPOT` points at (it must contain `scriptlets`),
   `library/` of a source checkout, or the built-in library in `%USERPROFILE%\AhkCraft\library`.
3. **Lint a scriptlet.** Pick one in the list and lint it. Findings come from the Rust linter in
   this repo; nothing is run.
4. **Run it.** Run starts the scriptlet through the bridge on port 10764 and starts the bridge
   first if it is down. Stop ends the scriptlet again.
5. **Close the window.** The bridge and any helper scripts keep running; AhkCraft never calls
   `/exit` on the bridge.

## Functions

The window lists scriptlets from the script library, talks to the bridge on 10764 for run and stop, and lints `.ahk` with the **in-craft Rust linter** (`lint_engine.rs`). CLI and MCP (`ahkcraft-mcp`) expose the same work without the GUI.

- **List scriptlets** from the depot. CLI: `ahkcraft-mcp list`.
- **Run and stop** a scriptlet through the bridge. CLI: `ahkcraft-mcp run ID`, `stop ID`.
- **Bridge**: start or end it without the window, or see the dashboard at
  `http://127.0.0.1:10764/dashboard`. CLI: `ahkcraft-mcp bridge start`, `bridge stop`.
- **Lint** one scriptlet or the whole tree. CLI: `ahkcraft-mcp lint ID`, `lint-tree`.
- **Status**: depot found, script count, bridge up. CLI: `ahkcraft-mcp status`.
- **Library**: which folder is in use, and which scripts an update left alone because you changed
  or deleted them. CLI: `ahkcraft-mcp library`.
- **Scriptlet and developer operations** for agents. CLI: `scriptlet-ops OP [ID]`,
  `dev-ops OP [prompt]`. MCP tools: `scriptlet_ops`, `ahk_dev_ops`.

## Usage

File, Refresh asks the depot and the bridge again. View switches Dark, Light, English, and Deutsch. Chat answers `no model selected` until a model is chosen. Help holds Command Palette, Keyboard Shortcuts, Licenses, and About.

### In the window

Pick a scriptlet, lint it, then run it; use File > Refresh after you add a script to the depot
or restart the bridge.

### On the command line

```text
ahkcraft-mcp status
ahkcraft-mcp lint-tree
ahkcraft-mcp run <ID>
```

Each prints its result; `status` reports the script count and whether the bridge is up.

### For agents (MCP)

```text
ahkcraft-mcp --mcp --automation-read-root <depot> --automation-write-root <depot>
```

The agent gets `scriptlet_ops` and `ahk_dev_ops`. Use these, not the legacy Python
`autohotkey-mcp`.

## Tips

Helper scripts such as the iPad scroll strip are ordinary AutoHotkey processes. Quitting AhkCraft does not stop them and does not call `/exit` on the bridge.

- Lint before you run: `lint ID` catches mistakes without executing anything.
- `lint-tree` checks the whole depot in one go, handy after editing several scripts.
- Point `AHKCRAFT_DEPOT` at another folder (with a `scriptlets` subfolder) to try scripts
  outside the library.
- The iPad strip and the LookCraft search look for neighbouring repos in the folders above the
  script. If yours are elsewhere, set `AHK_FLEET_ROOT` (iPad strip) or `LOOKCRAFT_CLI` (path of
  `lookcraft-cli.exe`).
- `.\start.ps1 -Smoke` is the quick check after an update.
- File > Refresh re-reads the depot and the bridge; no restart needed.

## Other Crafts

DevCraft is the fleet cockpit. AhkCraft does not take its jobs. The **script library** and the **bridge** that runs scripts are part of AhkCraft. Agent tools live here in **`ahkcraft-mcp`**, not in legacy Python `autohotkey-mcp`.

## Common Pitfalls & Safety

- **Running a scriptlet runs real AutoHotkey code** with your user rights: it can press keys,
  move the mouse and type into whatever window has focus. Lint and read a script before you run
  it, especially one an agent wrote.
- **The bridge outlives the window.** Closing AhkCraft leaves the bridge on port 10764 and any
  helper scripts running. Stop scripts with Stop (or `ahkcraft-mcp stop ID`) when you are done, and the
  bridge with `ahkcraft-mcp bridge stop`.
- **"Port 10764 is taken"** names the program that has it. End that program yourself; AhkCraft
  never does.
- **The MCP write root is where agents may write.** `--automation-write-root` lets an agent's
  operations write under that folder; point it at the depot only, never at your home folder. The server
  never unpacks the script library: on a new PC run `ahkcraft-mcp library` once first.
- **Some developer operations still call Python** (`dev-ops` generate and help) until plan step
  T3R-b is done. Do not add new Python dependencies.

## Planned Extensions

From `mcp-central-docs/projects/ahkcraft/PLAN.md` (as of 2026-12-13); T1 to T3 are shipped, the
pure Rust rebuild (T3R) is in progress:

- `ahk_dev_ops` help in Rust, without the Python help bridge (T3R-b).
- `ahk_dev_ops` generate in Rust, talking to a local model and writing only under
  `scriptlets/ai_generated/` (T3R-b).
- Remove the Python bridge scripts from this repo (T3R-b).
- Retire the old `autohotkey-mcp` and `autohotkey-linter` as agent entry points and point IDE
  MCP configs at `ahkcraft-mcp` (T3R-c).
