# AhkCraft - product requirements

> **Disclaimer:** AhkCraft is not for piracy, for breaking copy protection or for collecting metadata from grey sources, and it gives no advice on torrents or piracy sites.

Status: 2026-12-31, version 0.2.0.

## Part 1: for people

You have a small script that turns a messy clipboard into clean text. Another one puts a scroll strip on the screen that you can use from an iPad. A third one opens your notes with one key. Each took an evening, each saves minutes every day, and after a year there are seventy of them in a folder. Which one was it again? Does it still work? Is it running right now?

AhkCraft is the place for those scripts. They are written for AutoHotkey, a free Windows program that presses keys, moves windows and reacts to shortcuts. You open AhkCraft, type a word, and see the script with a sentence on what it does and which keys it uses. You can read it, have it checked for mistakes, change it, start it and stop it. If you prefer a web page, there is one with a card for each script. You can close the window; your scripts go on working.

If you work with an AI assistant, it can use the same functions through the Model Context Protocol, a common way for assistants to use programs. You decide which folder it may read and which it may change.

What AhkCraft does not do:

- It does not replace AutoHotkey. You install that yourself, and it runs the scripts.
- It does not judge whether a script is safe. It finds mistakes, not bad intentions. Read a script before you start it.
- It does not send your scripts anywhere. Only if you set up a chat model and write to it does the open script go to that model.
- It works on Windows only.

---

## Part 2: engineering and acceptance

### Decisions by Sandra

- 2026-12-06: name `ahkcraft`; **no Python in AhkCraft**. The former Python agent server and linter are rebuilt in Rust, with full command line and MCP.
- 2026-12-31: AhkCraft absorbs all of `autohotkey-mcp`, the bridge and the script collection, and becomes standalone. This replaced the earlier rules that the library stays in `autohotkey-tools`, must not be copied, and that AhkCraft must not serve port 10764.

The first specification of 2026-12-06, with the survey of crates.io and the admission to the Craft family, is kept unchanged in the Craft family's own documentation (`mcp-central-docs`, `projects/ahkcraft/PRD.md`).

### Why it is its own app

DevCraft is the cockpit for repositories. WinCraft manages Windows. CoderCraft is a code editor. AhkCraft is the AutoHotkey workstation: library, bridge, linter and agent tools in one Rust app.

### Requirements

| Area | Requirement | State 2026-12-31 |
|---|---|---|
| Library | Lists scripts with category, hotkeys and description, also when the bridge is down | done |
| Library | An update never overwrites a changed script or restores a deleted one | done |
| Run, stop | Through the bridge; the bridge is started if it is down; exactly the named script is stopped | done |
| Lifetime | Closing the window ends neither the bridge nor a script | done |
| Bridge | This PC only, foreign web sites refused, only scripts of the library | done |
| Bridge | Names the program that holds the port and never ends it | done |
| Linter | In Rust, same rule names as the old linter; nothing is run | done |
| Editor | Save keeps the previous text; unsaved text is not lost by picking another script | done |
| Agents | No start without read and write folder; nothing outside them is read or written | done for `scriptlet_ops`, `ahk_lint`; the bridge copy is the exception |
| Generate | Writes only under `scriptlets/ai_generated/`; in Rust; the description goes to a model on this PC only | done |
| Build | A form gives a working script without a language model; text typed into it never becomes code; the result opens in the editor and is not run | done |
| Promote | Enters a script in `metadata.json` only if the check passes, or with `force` | done |
| Help topics | In Rust | done |
| Window | Shared shell: menus, Help Center, palette, chat, zoom, skins, English and German, welcome screen | done |
| Hotkeys | Overview with collisions | open |
| Release | Installer, plain programs, `.mcpb`; tried on a clean Windows with only AutoHotkey v2 | done, 0.2.0 is a pre-release |

### Ports

| Port | Used by |
|---|---|
| 10764 | The AhkCraft bridge |
| 10746, 10747 | Old `autohotkey-mcp`; not used by AhkCraft |
| 11076, 11077 | Old `autohotkey-linter`; not used by AhkCraft |

The window has no port. MCP uses standard input and output.

### Out of scope

- Porting the scripts to Rust.
- An interpreter that replaces `AutoHotkey64.exe`. The crate `ahk` is a reference for rules, not a replacement.
- Python, FastMCP, or calls to `autohotkey-mcp` or `autohotkey-linter`.

### Acceptance

`just ci`, `just gates` and `just smoke` pass; every page is looked at in light and dark, English and German; a second agent reviews the change. Roadmap: [TIERED_PLAN.md](TIERED_PLAN.md).
