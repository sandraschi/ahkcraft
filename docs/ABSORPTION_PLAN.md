# AhkCraft absorbs autohotkey-mcp: plan

Status: APPROVED by Sandra in chat, 2026-12-31. Phases 0 and 1 are done. Phase 2 is done and port 10764 on Goliath is switched. The folder limits, help and generate of phase 3 (no Python left) and most of phase 4 are done too.
Written: 2026-12-31, claude.
Directive (Sandra, chat, 2026-12-31): "ahkcraft has to swallow all of autohotkey-mcp, including the bridge and the script collection so it becomes standalone."

## Goal

One repo and one program. On a PC with only AutoHotkey v2 and AhkCraft installed, every script lists, runs, stops, lints, generates and promotes, from the window, the command line and MCP. No Python, no sibling repos, no second server.

Done means: with `autohotkey-mcp`, `autohotkey-tools` and `autohotkey-linter` renamed out of the way, the whole acceptance list at the end passes.

## What the survey found

1. **The bridge and the scripts are not in autohotkey-mcp.** They live in `autohotkey-tools`. This plan therefore absorbs two repos. The third, `autohotkey-linter`, was already ported to Rust on 2026-12-06.
2. **This reverses the 2026-12-06 PRD**, which says "do not copy the script library", "do not bind 10764" and "the depot stays in autohotkey-tools". The no-Python rule stays.
3. **The bridge is open to any web page.** It answers plain GET requests on `/run/<name>` and `/stop/<name>` with no check on who is asking, and sends `Access-Control-Allow-Origin: *` (confirmed on the live bridge). A page open in the browser could start or stop a scriptlet. Not tried as an attack; browsers may block part of it.
4. **Stop matches too much.** The bridge uses the name as a pattern against every AutoHotkey command line. Stopping `quick_notes` would also stop a script called `my_quick_notes`. Confirmed in phase 0 with dummy scripts. The name is a regular expression, so `/stop/.` would stop every AutoHotkey script.
5. **The bridge is AutoHotkey that writes a PowerShell web server into `%TEMP%` and starts it.** At start it also kills whatever holds port 10764.
6. **The red HUD's stop button does nothing.** It sets a flag that no code outside `cua_hud.py` reads.
7. **AhkCraft still calls Python** for `generate` and `help`, and has no `list_prompts`, `refine_prompt` or `macro_ops`. Its `stop` ignores `pid`. `promote` treats a failed lint run as a pass.
8. AhkCraft has 11 tests. The T1 release floor is 20.
9. **The bridge never reports a running script** (found in phase 0). `running` is always `false`, because the generated PowerShell compares with the literal text `$scriptPath`. The dashboard's "Running now" and AhkCraft's `list_running` have been empty for that reason.

## Approaches

| | How | Trade-off |
|---|---|---|
| **A. Rebuild the bridge in Rust, move the scripts in (recommended)** | AhkCraft serves 10764 itself with the same addresses. Scripts live in `library/` and are built into the exe | Most work. Fixes findings 3 to 5. Really standalone |
| B. Copy the bridge file as it is | `ScriptletCOMBridge.ahk` moves into `library/` | Quick, but keeps findings 3 to 5 and a PowerShell server |
| C. No bridge, run scripts directly | The window and MCP each start AutoHotkey | Simplest, but the dashboard and the iPad scroll strip's dashboard button lose port 10764 |

## Design

### Bridge

- A module in `ahkcraft-core`, started as `ahkcraft-mcp bridge serve` or `ahkcraft-app --bridge-serve`. Either program can start it from its own exe, without a console window.
- A separate process, so it and running scripts survive closing the window, as today.
- Same addresses: `/`, `/status`, `/scriptlets`, `/run/<name>`, `/stop/<name>`, `/dashboard`, `/exit`, `/restart`. Same JSON fields. New: `/api/status` with program name, version, PID and library path, so a client can tell the new bridge from the old one.
- Built on `craft-http-server` from `craft-libs` (bounded requests, loopback host checks), pinned to an exact revision.
- Refuses requests from other web sites (`Origin` and `Sec-Fetch-Site`). No wildcard CORS.
- Runs only ids found in the library. Stop matches the full script path, or one PID.
- If something else holds 10764 it reports who, and never kills it.
- Process list and stop through a safe crate (`sysinfo`), because the repo forbids unsafe code.
- The old tray menu and Ctrl+Alt+E become buttons in the window plus `bridge stop`.

### Script library

- Source of truth: `ahkcraft/library/`, same inner layout as the depot (`scriptlets/`, `sop/`, `docs/`, `resources/`), because scripts reach for `..\sop` and `..\docs`.
- Built into the exe, about 100 text and SVG files. The first run unpacks it to `%USERPROFILE%\AhkCraft\library`. Not `%LOCALAPPDATA%`: a server started by the Claude desktop app can get a private copy of that folder, so the window and the agent would see different scripts.
- Updates replace only files the user has not changed (hash list). Changed files are kept and reported. Deleted files stay deleted.
- Lookup order: `AHKCRAFT_DEPOT`, saved setting, `library/` in a repo checkout, the user folder. On Goliath that means the repo checkout, so promoted scripts and macro edits land in git.

| Item | Decision |
|---|---|
| 69 current scripts, `metadata.json`, macros, help and safety topics, chess pieces, dashboard | Move in |
| 3 lib files the scripts include (`ScriptletErrorHandler`, `GdipHelper`, `JSON`) | Move in |
| 13 other lib files, included by no script, mostly by thqby | Move in once the licence is confirmed, with `ATTRIBUTION.md` rows |
| `quick_notes.ini`, `scroll_widget.ini` (personal, not in git) | Copy on Goliath only, never commit |
| `stockfish.exe` (77 MB, not in git) | Copy on Goliath only. Elsewhere the chess script says where to get it |
| `v1/`, `_archive/`, `junk/`, one-off fix scripts, old launchers and reports | Stay in the archived repo. The bridge skips `v1/` and `_archive/` today |

### Everything in autohotkey-mcp

| Today | In AhkCraft |
|---|---|
| `scriptlet_ops` (7 operations) | Exists. Add stop by `pid`, PIDs in `list_running`, honest lint failure in `promote` |
| `ahk_dev_ops` generate, refine_prompt, list_prompts | Rust. Models through `craft-ai-core`, as the fleet LLM standard requires |
| `ahk_dev_ops` help, show_help (6 levels) | Rust, text files built in. `show_help` points at the window and `/dashboard` |
| `macro_ops` (list, get, upsert, delete) | Rust. Same file format, since `macro_expander.ahk` reads it |
| 5 MCP prompts, 3 `ahk://prompts` resources, authoring skill | Rust, through `craft-mcp-server` |
| 6 Prefab cards | Dropped: FastMCP only. The same data comes back as structured results |
| Generation by MCP sampling | Dropped: `generate` uses the configured model. No model gives a clear error and writes no file |
| Web app on 10746 and 10747 | Window pages: Scripts, Running, Generate and Chat (personas, presets, streaming), Macros, Help, Settings, Log |
| `POST /tool` and REST API | Dropped. CLI and MCP cover it |
| Red "at work" HUD | Small always-on-top window, with a stop button that stops the scripts the agent started |
| Tauri shell, NSIS config, Python mcpb | Replaced by the craft installer and a Rust `.mcpb` |

AutoHotkey itself is not bundled. The welcome screen checks for it and links to the installer.

## Work phases

Each phase ends in a state that works, with a session-log entry. At most 10 files per commit. Phase exits are checked by a different agent.

### Phase 0: safety net

- Claim `ahkcraft`, `autohotkey-tools`, `autohotkey-mcp`.
- `dashboard.html` in `autohotkey-tools` has 263 uncommitted new lines from 18 December. Review and commit them there first, or the import loses them.
- Record today's answers as test fixtures: `/scriptlets` (69 rows), all help levels, prompt catalog, personas, macros, generate validation cases.
- Verify: fixtures committed, both old repos clean and pushed.
- Result 2026-12-31: `dashboard.html` committed unchanged as `ef92d9e` in `autohotkey-tools`. Recordings and their known faults: `crates/ahkcraft-core/tests/fixtures/legacy/README.md`. Still open: the push of `ef92d9e`, and three untracked leftovers in `autohotkey-tools` (`__pycache__/`, `_widget_ui.err.txt`, `scriptlets/_puzzle_look.png`), left alone.

### Phase 1: script library moves in

- Import about 100 files in about 11 commits, each naming the source commit.
- Library lookup, unpacking and update rules in a new `library.rs`.
- Replace the fixed `D:\Dev\repos` paths in `ipad_scroll_widget.ahk` and `lookcraft_quicksearch.ahk` with a setting, or a clear message when the target is missing.
- Ignore logs and personal files under `library/`.
- Verify: the catalog equals the 69-row fixture. Tests cover first unpack, update with a changed file, update with a deleted file.
- Result 2026-12-31: 87 files imported from `ef92d9e` in 9 commits; the only change is em dashes to hyphens, because the fleet text guard refuses them. Ids, paths and header descriptions equal the fixture. Names and categories come from `metadata.json`, so they differ from the old bridge's guesses.
- Lookup order until phase 2 (since then without `autohotkey-tools`): `AHKCRAFT_DEPOT`, sibling `autohotkey-tools`, `library/` of a checkout, unpacked copy in `%USERPROFILE%\AhkCraft\library`. The old repo stays ahead of our own library because the old bridge starts scripts from there. **Phase 2 must move it out of the list.** Until then an edit in `library/` has no effect on a machine that has `autohotkey-tools`.
- The saved setting for the folder waits for the Settings page in phase 4.
- Left in the old repo: 13 chess SVG files (no script uses them, origin not recorded), 13 unused files of `lib/`, `scriptlets/docs/`, other script READMEs, `ollama_chat.ini`, `test_result.txt`. `quick_notes.ini`, `scroll_widget.ini` and `stockfish.exe` are personal or local: copy them on Goliath at the phase 2 switch.
- `metadata.json` and `macros.md` are single files. Someone who edited theirs keeps it and does not get new entries.
- `/validate` of AutoHotkey gave the same result for all 69 scripts as in the old repo. On Sandra's request all scripts were then searched for names and rules v2 does not have, and 25 were fixed: missing functions and variables (`DriveGetSpace`, `SoundGet`, `Clipboard`, `A_MyPictures`, `DirGetParent`), array methods (`Sort`, `Join`, `IndexOf`, `Slice`, `Reverse`), changed `SubStr` counting, variables hiding a class (`gui := Gui()`), callbacks that all used the last loop value, functions not declaring shared variables.
- Not proven by use: the fixed scripts load without errors, and the replacement calls were tried in a small test, but the windows were not clicked through. `macro_expander`, `prompt_snippets_bank` and `text_expander` hang or crash `/validate`, reason unknown, so they were only searched as text. Unused leftovers: `SelectModel` in `eliza`, `A_WorkingSet` and `A_CPUUsage` in `autohotkey_debug_helper`.
- Check scripts only with warnings sent to stdout (`#Warn All, StdOut` in a copy). Plain `/validate` opens a message box per warning.
- `JSON.ahk` is by thqby (MIT). Its removed licence notice is back.
- Checked by a separate agent, which compared all 87 files and found seven defects in the new code, all fixed: one locked file no longer blocks the library, a halted update no longer freezes files, only files in git are built in, the MCP server never unpacks (run `ahkcraft-mcp library` once on a new PC).

### Phase 2: bridge in Rust

- Server, process list, run, stop, dashboard page. Developed on a test port, not 10764.
- Tests first for: foreign origin refused, path tricks refused, `quick_notes` does not stop `my_quick_notes`, port taken, bridge survives its parent.
- Tests also for: a started script is reported as running, and a script in a subfolder can be started.
- Move the dashboard over and correct its text about the old repos. Lesson 6 of its school is also wrong: the description line needs a colon (`; @description: ...`), `@name` is not read, and drafts in `ai_generated` do appear in the list.
- Verify: answers match the fixtures, except the faults listed in their README. Then switch 10764 on Goliath, with Sandra's OK because it stops the running bridge. Dashboard and iPad strip checked by hand.
- Way back: stop the new bridge, start `ScriptletCOMBridge.ahk`.
- Result 2026-12-31: built in `bridge_server.rs`, `processes.rs`, `detached.rs`. All recorded answers match except the listed faults, and three choices: a name without `.ahk` also starts, `OPTIONS` gets 405, categories come from `metadata.json`. Tried with real AutoHotkey and in the browser on a free port: run, list, stop, restart, dashboard.
- `/scriptlets` also lists `pids`, and `/stop?pid=` ends one copy.
- The bridge is started through PowerShell `Start-Process`. Started directly it keeps the pipes of its caller open, and whoever reads the output of `ahkcraft-mcp run` waits until the bridge ends (measured). Rust has no stable switch for that yet.
- It runs from a copy in `%USERPROFILE%\AhkCraft\bridge`, because a running program cannot be replaced and `start.ps1` took it for the open window. The phase 5 installer must still stop it to update it.
- A client refuses a bridge with another library, the old bridge included.
- `craft-http-server` brings 74 more packages into `Cargo.lock` through `craft-platform`; all pass `cargo deny`.
- Checked by a separate agent: 15 findings, 13 fixed. A bridge that fails to start now says how to see the reason. The fixes were not reviewed again. Left: `autohotkey-mcp` raises an error where it used to return a text, because errors now have an error status (that repo is retired in phase 6); `HANDOVER.md` is old and stays as it is.
- Switched on Goliath 2026-12-31: the three personal files are copied, the dashboard loads and the iPad strip was started through the bridge. Still open: tapping the strip on the iPad.

### Phase 3: agent tools, no Python

- Help, prompts, personas, refine, generate, macros, MCP prompts and resources.
- Fix the read and write roots (`AutomationRoots` in `ops.rs`), found by the phase 1 review: a resolved root starts with `\\?\`, script paths do not, so `get_source`, `get_metadata`, `promote` and `generate` are refused on Windows even inside the root. Compare resolved paths, and refuse `..` in a script id first: today only this bug stops it. **Done 2026-12-31**, with a test; `ahk_lint`, `ahkcraft_status`, `ahk_bridge` and `save` came with it.
- Delete `python_bridge.rs` and both `scripts/ahk-*-bridge.py`. **Done 2026-12-31**: `generate.rs` and `help.rs`, checked against the recorded answers and with `gemma4:12b`. Open: prompts, personas, refine, macros, MCP prompts and resources.
- Verify: fixtures match, and no `python` or `uv` call remains in `crates/` or `scripts/`.

### Phase 4: window

- The pages in the table above, saving edits back to the library, hotkey list with collisions, category filter, HUD, welcome screen (3-3-1).
- Result 2026-12-31, on the shared shell `craft-biz-ui`: Library with search and category filter, editor that saves, Checks, Setup, welcome screen. Open: hotkey list with collisions, HUD, the other pages of the table.
- Verify: every page tried in the running app, light and dark, English and German.

### Phase 5: standalone proof and release 0.2.0

- `Mcpb = $true`, README feature matrix, `docs/gaps.md`, `LICENSE-APACHE` with the full text (open beta finding).
- Installer stops a running bridge before replacing the exe, then starts it again.
- Result 2026-12-31: bundle, INSTALL.md and full licence text are done. The bridge runs from its own copy, so the installer need not stop it; the program replaces a bridge of an older version at the next Run.
- Verify: the acceptance list in Windows Sandbox with only AutoHotkey v2 installed. Publishing needs Sandra's go.

### Phase 6: retire the old repos

- Update `MASTER_MCP_CONFIG.json`, port registries (free 10746, 10747, 16046; 10764 now AhkCraft), fleet registry, start files, `calibre-mcp` `fleet.py:28`, `depot-mcp` `ImportPage.tsx:9`.
- READMEs of the old repos point to AhkCraft.
- After a week of real use, and only with Sandra's go: archive `autohotkey-mcp`, `autohotkey-tools`, `autohotkey-linter` on GitHub. Archive, not delete. Local folders stay until she says otherwise.

Order: 1, 2, 3, 4, 5, 6, one agent at a time, because phases 1 to 3 touch the same core files.

## Acceptance list

With the three old repos out of reach:

1. A fresh install lists 69 scripts.
2. Run, list running, stop, and stop one of two copies by PID.
3. Close the window: the script and the bridge keep running, and the dashboard still loads.
4. A request from another web site is refused.
5. Generate with a local model, lint, promote, and the script appears in the list.
6. Add a macro through MCP, and `//name` expands in Notepad.
7. An edited script survives an update.
8. The window and an MCP server started by Claude Desktop show the same library.
9. `just ci` and `craft-floor` pass, with at least 20 tests.

## Risks

| Risk | Answer |
|---|---|
| Two bridges fight over 10764 | `/api/status` identifies the new one; it never kills the old one |
| Two copies of the scripts drift apart | `autohotkey-tools` takes no script edits after phase 1 |
| Prank and personal scripts in a public installer | They are already public in `autohotkey-tools`, so nothing new is exposed |
| Antivirus flags an unsigned exe that starts scripts | Tested in Sandbox in phase 5, recorded in `docs/gaps.md` |

## Not in this plan

Rewriting scriptlets in Rust, replacing the AutoHotkey engine, starting the bridge at sign-in, full lint comparison with the old Python linter, fixing individual scripts. One to file separately: `ipad_scroll_widget.ahk` has written an 81 MB log.
