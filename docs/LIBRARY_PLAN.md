# Script library: review and plan

Status: proposal of 2026-12-31. Nothing has been removed. Sandra decides.

All 69 scripts were read, not run. The gravest claims were checked a second time in the code; the rest are findings from reading and must be confirmed when a script is worked on.

## Result

| Group | Scripts |
|---|---|
| Keep, after repairs | 22 |
| Personal: keep for Sandra, do not ship | 3 |
| Retire | 44 |

Why so many: scripts that show random numbers as measurements, that call themselves AI and contain none, that do less than Windows itself, or that can harm the person using them. `ScriptletErrorHandler` hides errors in tray messages and a log, so broken scripts went unnoticed.

## Keep, after repairs

| Script | To do |
|---|---|
| `quick_notes` | **First:** a Format menu item replaces the whole note with the selected text; a deleted note comes back |
| `system_shortcuts` | Ask before shutdown and restart; remove the taskbar functions that do not work |
| `tetris_classic` | Hangs when the first piece lands (`row.Has(0)` tests the position, not the value) |
| `text_expander` | Write anew with real abbreviations that expand while typing |
| `macro_expander` | Make `//name` work; take over the prompts of `prompt_snippets_bank` |
| `text_transformer_pro` | Work on the selected text; buttons overlap |
| `window_management` | Respect the taskbar, no Windows keys taken over |
| `media_controls` | Remove the brightness function, which changes the volume |
| `quick_launch` | Other keys: it takes Win+E, Win+V and others |
| `ahk_launcher` | Repair show and hide; replaces the two other launchers |
| `ipad_scroll_widget` | Neutral defaults instead of Sandra's apps and ports; limit the log |
| `mcp_log_analyzer` | Check boxes are ignored |
| `mcp_config_manager` | Server list stays empty; saving can damage the Claude settings. Repair before the next release or leave out |
| `eliza` | Its model mode cannot work; make it work with Ollama |
| `chess_stockfish` | Ask for the engine's path; castling and en passant are missing |
| `sudoku` | More than one puzzle |
| `classic_frogger` | Collisions never happen |
| `qbert_game` | Give it enemies, or another name |
| `pacman_classic` | Pause does not stop the player |
| `word_games` | Window cannot be opened again |
| `PuzzleGame`, `classic_pong` | Work by the code; only wrong hints |

## Personal, not shipped

`lookcraft_quicksearch` (needs LookCraft), `opencode_typo_watcher`, `claude_desktop_restart` (ends every `python.exe` and `claude.exe` on the PC; repair that too).

## Retire

| Reason | Scripts |
|---|---|
| Invented numbers or results | `system_monitor_pro`, `music_controller_pro`, `dev_context_music`, `github_repo_manager`, `mcp_troubleshooter`, `office365_automation` |
| "AI" without AI | `ollama_chatbot`, `ai_code_assistant`, `smart_assistant_pro` |
| Can lose work, disturb or frighten | `pranks`, `classic_pranks`, `corporate_pranks`, `annoying_sounds` (fake Windows Defender scan), `fun_animations`, `workflow_automator_pro` (minimizes the active window), `ide_shortcuts`, `windows_cleanup_robot` |
| Shell without function | `macro_recorder_pro`, `macro_editor_pro`, `action_automation_builder_v2`, `code_formatter_pro`, `git_assistant_pro`, `mcp_development_cycle`, `mcp_server_scaffolding`, `video_filename_scrubber`, `mini_games_collection`, `fun_games` (rescue Snake) |
| Windows or AhkCraft does it better | `volume_control`, `window_snapping`, `window_manager_pro`, `system_monitor`, `system_info`, `clipboard_manager`, `smart_clipboard_manager`, `help_system_pro`, `security_guide_pro`, `autohotkey_warning`, `scriptlet_tester`, `autohotkey_debug_helper` |
| Merged into another script | `ScriptletLauncher`, `game_starter_popup`, `prompt_snippets_bank`, `chess_help` |
| Little use | `blender_helper_popup` |

They stay in the git history and in `autohotkey-tools`.

## New scripts

Each shows something from "Why AutoHotkey" in the README.

| Script | What it does |
|---|---|
| Model on the selection | Select text in any program, press a key: a model on this PC translates, shortens or corrects it and puts the result in its place, after a preview |
| Autocorrect | Your own typing mistakes and abbreviations, German and English, added with a key |
| Caps Lock layer | Arrows, Home, End and Delete under the fingers; Caps Lock alone stays available |
| Dialog watcher | Answers dialogs you list by title, and logs each one |
| Window layouts | Saves where all windows are and puts them back, for example after docking |
| Type the clipboard | Types the text where pasting is blocked, such as remote consoles |
| Wheel on the taskbar | Mouse wheel over the taskbar changes the volume |
| Excel on a key | Example for COM: selected rows from any program into the open workbook |
| Key overview | Shows the keys of all running scripts (belongs to absorption phase 4) |

## Rules for every script

1. It does what its description says. No invented data, no buttons that only show a message.
2. Tried by hand with the current AutoHotkey 2.0, and the check has no findings.
3. No key that Windows uses, no Escape for all programs, and no Ctrl+Alt with Q, E or M: on German keyboards those are @, the euro sign and the micro sign.
4. No Ctrl+Alt key that another script of the library uses.
5. Nothing personal: no paths, names or ports of one PC.
6. It asks before it deletes, overwrites, sends or shuts down.

## Order

1. Take the retired and personal scripts out, in steps of at most 10 files. Check first what an update does with unchanged copies in `%USERPROFILE%\AhkCraft\library`.
2. Repair the 22, beginning with `quick_notes`, `system_shortcuts` and `tetris_classic`.
3. Write the new ones, beginning with "Model on the selection".
4. Release 0.3.0. Announce AhkCraft only after that.
