# AutoHotkey v2 - Quick Reference

## What Is AutoHotkey?

AutoHotkey (AHK) is a free Windows scripting language for automation. Scripts
are plain `.ahk` files that react to hotkeys, window events, or timers and can
control the keyboard, mouse, GUI, files, clipboard, COM objects, and HTTP.
**v2** is the current branch - cleaner syntax, proper functions, strict typing
compared to legacy v1.

## AhkCraft

**AhkCraft** looks after a library of AutoHotkey v2 scripts, in a window, on the command line and
for AI assistants (`ahkcraft-mcp`):

- List, run and stop scripts, read and change their text
- Check scripts without running them
- Write new scripts from a description, with a language model on this PC

Level `tools` lists all agent tools. The bridge that runs the scripts uses port `10764`.

## Three Things to Know About v2

1. **`#Requires AutoHotkey v2.0+`** at the top of every script - no exceptions.
2. **Function call syntax everywhere.** `MsgBox("text", "Title", "OK")` not `MsgBox, text`.
3. **Hotkeys two ways.** `^!c::MyFn()` or `^!c:: { ... }` for fixed keys, `Hotkey("^!c", MyFn)` for keys chosen while the script runs. The v1 form with `return` at the end is gone.

## Minimal Working Script

```ahk
; @name: Hello World
; @description: Pops a message on Ctrl+Alt+H
; @version: 1.0.0
; @category: productivity
; @hotkeys: Ctrl+Alt+H
#Requires AutoHotkey v2.0+
#SingleInstance Force
Persistent()

OnError(LogErrors)

Hotkey("^!h", ShowHello)

ShowHello(*) {
    MsgBox("Hello from AHK v2!", "Hi", "Icon!")
}

LogErrors(e, *) {
    FileAppend("[" FormatTime(A_Now) "] " e.Message "`n", A_ScriptDir "\errors.log")
}
```

## v1 -> v2 Cheat Sheet

| v1 | v2 |
|----|----|
| `^!c::` ... `return` | `^!c:: { ... }` or `Hotkey("^!c", MyFn)` |
| `Gui, Add, Edit` | `gui.Add("Edit", ...)` |
| `Random, out, 1, 100` | `out := Random(1, 100)` |
| `StringUpper, out, in` | `out := StrUpper(in)` |
| `FileSelectFolder, out` | `out := DirSelect()` |
| `MsgBox, 4, Title, msg` | `MsgBox("msg", "Title", "YesNo")` |
| `MsgBox, 0, Title, msg, 10` | `MsgBox("msg", "Title", "T10")` |
| `Loop, %N%` | `Loop N { i := A_Index }` |
| `%var%` in strings | Bare `var` or concatenation |

## Hotkey Modifier Symbols

| Symbol | Key |
|--------|-----|
| `^` | Ctrl |
| `!` | Alt |
| `+` | Shift |
| `#` | Win |
| `*` | Wildcard (any modifier) |
| `~` | Don't block original key |
| `$` | Hook (prevents self-send) |
