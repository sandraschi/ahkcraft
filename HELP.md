# AhkCraft help

## Get Started

AhkCraft is the window in front of the AutoHotkey v2 library. Open it with `start.ps1` from this repo. The bridge on port 10764 is a separate AutoHotkey process. Leave it running when you close the window.

Sandra started the AutoHotkey work in spring 2025.

## Functions

The scaffold reports two facts: how many `.ahk` files sit in `autohotkey-tools/scriptlets`, and whether something is listening on 10764. Run and stop of a scriptlet still belong to that bridge. Lint still belongs to `ahk-lint`.

## Usage

File, Refresh asks the depot and the bridge again. View switches Dark, Light, English, and Deutsch. Chat answers `no model selected` until a model is chosen. Help holds Command Palette, Keyboard Shortcuts, Licenses, and About.

## Tips

Helper scripts such as the iPad scroll strip are ordinary AutoHotkey processes. Quitting AhkCraft does not stop them and does not call `/exit` on the bridge.

## Other Crafts

DevCraft is the fleet cockpit. AhkCraft does not take its jobs. The script library, the bridge, and the linter stay in `autohotkey-tools`, `autohotkey-mcp`, and `autohotkey-linter`.
