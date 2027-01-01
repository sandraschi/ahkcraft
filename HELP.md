# AhkCraft help

## Get Started

AhkCraft is the window in front of your AutoHotkey v2 scripts: find, read, check, edit, run. The bridge on port 10764 is a separate process of the same program that starts and stops the scripts. It keeps running when you close the window.

Sandra started the AutoHotkey work in spring 2025.

### First steps

1. **Open the window.** Start AhkCraft, or run `.\start.ps1` in a source checkout. The welcome
   screen shows whether the library, AutoHotkey v2 and the bridge were found.
2. **Find a script.** Choose **Open the library** and type in the search field at the top, or pick
   a category.
3. **Read and check it.** Click the script. You see what it does, its hotkeys and its text. **Check**
   (F7) looks for mistakes; nothing is run.
4. **Run it.** **Run** (F9) starts the script and starts the bridge first if it is down. **Stop**
   (Shift+F9) ends it again.
5. **Close the window.** The bridge and your scripts keep running; AhkCraft never ends them when it
   closes.

From a source checkout, `.\start.ps1 -Smoke` checks window and command line without opening a window; `start.ps1` refuses to open the window until this check passes.

## Functions

The same work can be done in the window, on the command line and by agents.

- **List scripts** of the library. CLI: `ahkcraft-mcp list`.
- **Run and stop** a script through the bridge. CLI: `ahkcraft-mcp run ID`, `stop ID`.
- **Edit and save** a script. The previous text stays beside it as `.ahk.bak`. MCP: `scriptlet_ops`
  with `save`.
- **Check** one script or the whole library with the Rust linter. CLI: `ahkcraft-mcp lint ID`,
  `lint-tree`.
- **Bridge**: start or end it, or see the dashboard at `http://127.0.0.1:10764/dashboard`.
  CLI: `ahkcraft-mcp bridge start`, `bridge stop`.
- **Status**: library found, number of scripts, bridge up. CLI: `ahkcraft-mcp status`.
- **Library**: which folder is in use, and which scripts an update left alone because you changed
  or deleted them. CLI: `ahkcraft-mcp library`.
- **Build a script** from choices: a key combination, an abbreviation or a timer starts a program, opens a folder, inserts a text, arranges the window. Without extra wishes it is put together from tested parts, with them the language model on this PC writes it. CLI: `ahkcraft-mcp build trigger=keys trigger_value=Ctrl+Alt+J action=program action_value=notepad.exe`.
- **New script from a description**, written by a language model on this PC (Ollama or LM Studio).
  It goes to `scriptlets/ai_generated/` and is not run. CLI: `dev-ops generate "what it should do" [name]`.
- **Help for writing AutoHotkey v2**. CLI: `dev-ops help [level] [topic]`.
- **Chat** with a model you set up. It can use the tools and asks before it changes or runs
  something.

The library is the folder in `AHKCRAFT_DEPOT` (it must contain `scriptlets`), `library/` of a source checkout, or the built-in library in `%USERPROFILE%\AhkCraft\library`.

## Usage (GUI, CLI & MCP)

### In the window

- **Library** lists the scripts; the open script has Run, Stop, Check, Save and Discard changes.
  What runs is the saved file, so save first.
- **Build** makes a new script from a form and opens it in the editor. It does not run by itself. Read it first, above all when the language model wrote it.
- **Checks** shows the findings. Click a place to open its script.
- **Setup** shows library, AutoHotkey and bridge, and the text for an agent's settings.
- **Edit > Preferences** has colours, language and zoom; Ctrl + mouse wheel zooms too.
- **Ctrl+K** opens the command palette, **F1** the help, **F5** reads library and bridge again.
- **Help > Welcome Screen...** shows the welcome screen again.

### On the command line

```text
ahkcraft-mcp status
ahkcraft-mcp lint-tree
ahkcraft-mcp run <ID>
```

Each prints its result; `status` reports the number of scripts and whether the bridge is up.

### For agents (MCP)

```text
ahkcraft-mcp --mcp --automation-read-root <library> --automation-write-root <library>
```

The agent gets `ahkcraft_status`, `scriptlet_ops`, `ahk_lint`, `ahk_bridge`, `ahk_dev_ops` and `ahk_build`. Use these, not the older Python `autohotkey-mcp`.

## Tips & Tricks

- Check before you run: it catches mistakes without starting anything.
- `lint-tree`, or **Check the library**, checks everything in one go, handy after editing several
  scripts.
- Point `AHKCRAFT_DEPOT` at another folder (with a `scriptlets` subfolder) to try scripts outside
  the library.
- Helper scripts such as the iPad scroll strip are ordinary AutoHotkey processes. Quitting AhkCraft
  does not stop them and does not end the bridge.
- The iPad strip and the LookCraft search look for neighbouring repos in the folders above the
  script. If yours are elsewhere, set `AHK_FLEET_ROOT` (iPad strip) or `LOOKCRAFT_CLI` (path of
  `lookcraft-cli.exe`).
- `.\start.ps1 -Smoke` is the quick check after an update of a source checkout.
- F5 re-reads the library and the bridge; no restart needed.

## Common Pitfalls & Safety

- **Running a script runs real AutoHotkey code** with your user rights: it can press keys, move the
  mouse and type into whatever window has focus. Check and read a script before you run it,
  especially one an agent wrote.
- **The bridge outlives the window.** Closing AhkCraft leaves the bridge on port 10764 and any
  helper scripts running. Stop scripts with Stop (or `ahkcraft-mcp stop ID`) when you are done, and
  the bridge with `ahkcraft-mcp bridge stop`.
- **"Port 10764 is taken"** names the program that has it. End that program yourself; AhkCraft
  never does.
- **The write folder is where agents may write.** `--automation-write-root` lets an agent change
  files under that folder; point it at the library only, never at your home folder. The server
  never unpacks the script library: on a new PC run `ahkcraft-mcp library` once first.
- **A chat model on the internet sees what you send it**, including the open script.
- **Read a script from a model before you run it.** It can do anything on this PC. A model whose
  name in Ollama ends in `:cloud` runs on the internet and sees your description.

## Planned Extensions

From `docs/TIERED_PLAN.md`, as of 2026-12-31:

- Prompt collection, personas and text macros of the old agent server (absorption phase 3).
- Retire the old `autohotkey-mcp` and `autohotkey-linter` as agent entry points and point agent
  programs at `ahkcraft-mcp` (T3R-c).
- Overview of all hotkeys with collisions (T5).

## Other Crafts

DevCraft is the fleet cockpit. AhkCraft does not take its jobs. The **script library** and the **bridge** that runs scripts are part of AhkCraft. Agent tools live here in **`ahkcraft-mcp`**, not in the older Python `autohotkey-mcp`.

LookCraft searches from one of the library's scripts, if it is installed.
