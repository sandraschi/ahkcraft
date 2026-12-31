# Known gaps

As of 2026-12-31.

- 19 of the 23 scripts in the library still have known faults, for example `mcp_config_manager` can damage the Claude settings when it saves. List and plan: [LIBRARY_PLAN.md](LIBRARY_PLAN.md).
- An update leaves scripts that were taken out of the library in the folder `AhkCraft\library` of people who already have them. A new installation does not get them.
- New scripts from a description need a language model on this PC. The model of the window's chat is not used for it.
- Prompts, personas, macros and resources of the old agent server are not here yet (absorption phase 3).
- No overview of hotkeys and their collisions yet (absorption phase 4).
- After an update the old bridge runs until the next Run or Stop, then the new version replaces it. Removing AhkCraft does not end the bridge: `ahkcraft-mcp bridge stop` first.
- Closing the window asks about unsaved changes, except while it is minimized or fully covered: then the shared shell closes it without asking, and the changes are lost. The shell needs a change for this.
- The window does not react while a script is written by a model, and for a moment while the bridge starts.
- Not tried: the bundle inside Claude Desktop itself, and the message boxes of the installer.
- The programs are not signed. How antivirus programs react to an unsigned program that starts scripts is not tested.
- The linter works with patterns, not with a parser. It can miss errors and report harmless lines. Complex rules of `v1_to_v2.json` are skipped, as in the old Python linter. It has the same rules as that one, but no automatic repair, no SARIF output and no `.ahklintrc` settings.
- The linter knows AutoHotkey 2.0. New words of the 2.1 test versions (modules, structs) have no rules.
- German is a machine translation that no person has reviewed. The other languages of the shared shell show AhkCraft's own texts in English.
- `HELP.md` and the script descriptions are in English only.
- On screens with scaling, a double click on the drag bar of the iPad strip puts it slightly past the right edge of its target window: the script counts its own width without scaling. Seen in the code, not tried.
- Windows only.
