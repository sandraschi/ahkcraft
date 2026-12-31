# Known gaps

As of 2026-12-31.

- `generate` and `help` of `ahk_dev_ops` still call the Python program `autohotkey-mcp`. Without it they fail and say so. In the window this is Insert > New Script from a Description. Plan step T3R-b.
- Prompts, personas, macros and resources of the old agent server are not here yet (absorption phase 3).
- No overview of hotkeys and their collisions yet (absorption phase 4).
- No public release and no `.mcpb` bundle (absorption phase 5). The installer does not stop a running bridge yet.
- Closing the window asks about unsaved changes, except while it is minimized or fully covered: then the shared shell closes it without asking, and the changes are lost. The shell needs a change for this.
- The window does not react while a script is written by a model, and for a moment while the bridge starts.
- The programs are not signed. How antivirus programs react to an unsigned program that starts scripts is not tested.
- The linter works with patterns, not with a parser. It can miss errors and report harmless lines. Complex rules of `v1_to_v2.json` are skipped, as in the old Python linter.
- German is a machine translation that no person has reviewed. The other languages of the shared shell show AhkCraft's own texts in English.
- `HELP.md` and the script descriptions are in English only.
- Windows only.
