# AhkCraft help

## Get Started

AhkCraft is the **Rust** window in front of the AutoHotkey v2 library. Open it with `start.ps1` from this repo. The bridge on port 10764 is a separate AutoHotkey process. Leave it running when you close the window.

Sandra started the AutoHotkey work in spring 2025.

## Functions

The window lists scriptlets from `autohotkey-tools`, talks to the bridge on 10764 for run and stop, and lints `.ahk` with the **in-craft Rust linter** (`lint_engine.rs`). CLI and MCP (`ahkcraft-mcp`) expose the same work without the GUI.

## Usage

File, Refresh asks the depot and the bridge again. View switches Dark, Light, English, and Deutsch. Chat answers `no model selected` until a model is chosen. Help holds Command Palette, Keyboard Shortcuts, Licenses, and About.

## Tips

Helper scripts such as the iPad scroll strip are ordinary AutoHotkey processes. Quitting AhkCraft does not stop them and does not call `/exit` on the bridge.

## Other Crafts

DevCraft is the fleet cockpit. AhkCraft does not take its jobs. The **script library and bridge** stay in `autohotkey-tools`. Agent tools live here in **`ahkcraft-mcp`**, not in legacy Python `autohotkey-mcp`.