# Scriptlet Catalogue

The scripts that come with AhkCraft. Several still have known faults; `docs/LIBRARY_PLAN.md` in the AhkCraft repository lists them.

## Productivity

- **Quick Notes** - markdown notes with a list, formatting, autosave, backups, search and export.  
- **Text Expander**, **Macro Expander** - insert prepared text.  
- **Text Transformer Pro** - change case, sort, remove duplicates, Base64, JSON.  
- **Quick Launch**, **AHK Launcher** - start programs and scripts.

## Development

- **MCP Log Analyzer** - scan Claude Desktop logs for known errors.  
- **MCP Config Manager** - edit the Claude Desktop configuration.

## System

- **System Shortcuts** - power, Explorer settings and Windows tools; `Ctrl+Shift+H` lists the keys.  
- **Window Management** - always on top, center, next monitor, transparency.  
- **Media Controls** - playback and volume.  
- **iPad Scroll Widget** - touch strip for scrolling.

## Games

- **Tetris**, **Pong**, **Frogger**, **Pac-Man**, **Q*bert**, **PuzzleGame**, **Sudoku**, **Word Games**, **Chess**  
- **ELIZA** - the classic conversation program.
- **Screen Pranks** - boss key (`Ctrl+Alt+Z`), fake blue screen (`Ctrl+Alt+Shift+W`), ants (`Ctrl+Alt+Shift+A`).
- **Craft Apps** - table of the installed craft apps with versions (`Ctrl+Alt+Shift+V`).

## What Every Scriptlet Shares

1. `OnError(LogError)` wired to `ScriptletErrorHandler`.  
2. Dedicated log file in `scriptlets\logs\`.  
3. Metadata header including name, version, hotkeys, tags, and CLI switches.  
4. F9 emergency stop and Escape-to-close (for GUIs).  
5. Timer clean-up and object disposal in error paths.

Consult the repo for additional scriptlets - new ones appear regularly as we continue burning down the rewrite backlog. If you add a scriptlet, mirror these conventions so the harness and launcher pick it up automatically.

